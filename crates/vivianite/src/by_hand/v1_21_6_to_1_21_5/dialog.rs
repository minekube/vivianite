//! What is in a dialog, and what a player has entered there
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_21_6to1_21_5/data/Dialog.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_21_6to1_21_5/data/Button.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_21_6to1_21_5/data/widget/Widget.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_21_6to1_21_5/data/widget/ItemWidget.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_21_6to1_21_5/data/widget/TextWidget.java

use super::input::{Input, Template};
use super::storage::{Dialogs, Shared, Step, TextAt, at, lock, shared, size_of};
use crate::java::{self, NULL, Tags};
use crate::key::strip_minecraft_namespace;
use crate::nbt::{Compound, Tag, TagKind, Text};
use crate::{Error, ErrorKind};
use std::sync::{Arc, OnceLock};

/// Dialogs can list others of the registry, even themselves. Java ends that with a full stack.
const MAX_DEPTH: usize = 16;
/// About so many bytes all dialogs in one can take together
const MAX_SIZE: usize = 8 << 20;

pub(super) const INVALID: ErrorKind = ErrorKind::Malformed("a dialog");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AfterAction {
    Close,
    None,
    WaitForResponse,
}

/// What stands in a slot
#[derive(Debug)]
pub(super) enum Widget {
    /// Several `TextWidget` that follow each other, a `MultiTextWidget`. There is always one.
    Texts(Vec<Option<TextAt>>),
    Item(ItemWidget),
    Input(Input),
    Button(Button),
    Dialog(Box<Dialog>),
}

#[derive(Debug)]
pub(super) struct ItemWidget {
    pub(super) id: Option<String>,
    pub(super) count: i32,
    /// There can be a description without a text
    pub(super) description: Option<Option<TextAt>>,
    pub(super) shows_tooltip: bool,
}

/// How wide things are doesn't matter in an inventory, so only what Java checks about it is here
#[derive(Debug)]
pub(super) struct Dialog {
    pub(super) widgets: Vec<Widget>,
    pub(super) title: Option<TextAt>,
    pub(super) external_title: Option<TextAt>,
    pub(super) can_close_with_escape: bool,
    pub(super) after_action: AfterAction,
    pub(super) action: Option<Button>,
    pub(super) yes: Option<Button>,
    pub(super) no: Option<Button>,
}

#[derive(Debug)]
pub(super) struct Button {
    pub(super) label: Option<TextAt>,
    pub(super) tooltip: Option<TextAt>,
    action: Action,
}

#[derive(Debug)]
enum Action {
    None,
    /// What an older text knows too. It has a copy of it, which is made as soon as somebody clicks.
    Event(TextAt, OnceLock<Shared>),
    /// Java looks for the address of a link of the server in the wrong place, so there is none
    Link,
    Command(TextAt),
    Custom(TextAt),
}

const CLICK_EVENTS: [&str; 7] = ["open_url", "run_command", "suggest_command", "show_dialog", "change_page", "copy_to_clipboard", "custom"];

/// A part of what a server has sent, and where it stands there
#[derive(Clone, Copy)]
pub(super) struct Part<'a> {
    source: &'a Shared,
    path: &'a [Step],
    pub(super) tag: &'a Compound,
}

impl Part<'_> {
    pub(super) fn text(&self, name: &'static str) -> Option<TextAt> {
        self.tag.contains(name).then(|| TextAt::new(self.source, self.path, name))
    }

    fn with<R>(&self, steps: &[Step], tag: &Compound, action: impl FnOnce(Part<'_>) -> R) -> R {
        let path = [self.path, steps].concat();
        action(Part { source: self.source, path: &path, tag })
    }

    /// `getListTag(name, CompoundTag.class)`
    pub(super) fn each<R>(
        &self,
        name: &'static str,
        mut action: impl FnMut(Part<'_>) -> Result<R, Error>,
    ) -> Result<Option<Vec<R>>, Error> {
        let Some(list) = self.tag.list_of(name, TagKind::Compound) else { return Ok(None) };
        let tags = list.tags().iter().enumerate().filter_map(|(index, it)| Some((index, it.as_compound()?)));
        tags.map(|(index, it)| self.with(&[Step::Name(name), Step::Index(index)], it, &mut action)).collect::<Result<_, _>>().map(Some)
    }

    /// Java has a list or a single one there
    fn one_or_each<R>(&self, name: &'static str, mut action: impl FnMut(Part<'_>) -> Result<R, Error>) -> Result<Option<Vec<R>>, Error> {
        match self.tag.compound(name) {
            Some(one) => self.with(&[Step::Name(name)], one, action).map(|it| Some(vec![it])),
            None => self.each(name, &mut action),
        }
    }

    fn button(&self, name: &'static str) -> Result<Option<Button>, Error> {
        self.tag.compound(name).map(|it| self.with(&[Step::Name(name)], it, Button::new)).transpose()
    }
}

/// `tag.getString("type")`, which has to be there
pub(super) fn type_of(tag: &Compound) -> Result<String, Error> {
    let of = tag.text("type").ok_or(INVALID)?;
    Ok(strip_minecraft_namespace(&of).into())
}

/// How wide or high something is, which nobody sees in an inventory
fn check_size(tag: &Compound, name: &str, otherwise: i32, max: i32) -> Result<(), Error> {
    if (1..=max).contains(&tag.int_or(name, otherwise)) { Ok(()) } else { Err(INVALID.into()) }
}

/// Another dialog in one. It is read when the first one isn't locked any more, as it can be the same one.
enum Other {
    Here(Vec<Step>),
    Of(Shared),
}

/// Makes a dialog and those in it
pub(super) struct Builder<'a> {
    dialogs: &'a Dialogs,
    left: usize,
}

impl<'a> Builder<'a> {
    pub(super) fn new(dialogs: &'a Dialogs) -> Self {
        Self { dialogs, left: MAX_SIZE }
    }

    /// `new Dialog` for all of a tag or for a part of it
    pub(super) fn dialog(&mut self, source: &Shared, path: &[Step]) -> Result<Dialog, Error> {
        self.read(source, path, 0)
    }

    fn read(&mut self, source: &Shared, path: &[Step], depth: usize) -> Result<Dialog, Error> {
        const TOO_BIG: ErrorKind = ErrorKind::Limit("dialogs in dialogs");
        if depth > MAX_DEPTH {
            return Err(TOO_BIG.into());
        }
        let (mut dialog, others) = {
            let whole = lock(source);
            let tag = at(&whole, path).ok_or(NULL)?;
            self.left = self.left.checked_sub(size_of(tag)).ok_or(TOO_BIG)?;
            self.read_part(Part { source, path, tag: tag.as_compound().ok_or(NULL)? })?
        };
        for other in others {
            let other = match &other {
                Other::Here(path) => self.read(source, path, depth + 1)?,
                Other::Of(source) => self.read(source, &[], depth + 1)?,
            };
            dialog.widgets.push(Widget::Dialog(Box::new(other)));
        }
        Ok(dialog)
    }

    fn read_part(&self, part: Part<'_>) -> Result<(Dialog, Vec<Other>), Error> {
        let tag = part.tag;
        let of_type = type_of(tag)?;
        let after_action = match &*tag.text_or("after_action", "close").to_uppercase() {
            "CLOSE" => AfterAction::Close,
            "NONE" => AfterAction::None,
            "WAIT_FOR_RESPONSE" => AfterAction::WaitForResponse,
            _ => return Err(INVALID.into()),
        };
        let mut dialog = Dialog {
            widgets: Vec::new(),
            title: part.text("title"),
            external_title: part.text("external_title"),
            can_close_with_escape: tag.boolean_or("can_close_with_escape", true),
            after_action,
            action: None,
            yes: None,
            no: None,
        };
        for body in part.one_or_each("body", Widget::body)?.into_iter().flatten() {
            match (dialog.widgets.last_mut(), body) {
                // `openDialog` puts texts together that follow each other
                (Some(Widget::Texts(before)), Widget::Texts(texts)) => before.extend(texts),
                (_, body) => dialog.widgets.push(body),
            }
        }
        dialog.widgets.extend(part.each("inputs", Input::new)?.into_iter().flatten().map(Widget::Input));

        let mut others = Vec::new();
        match &*of_type {
            "notice" => dialog.action = Some(part.button("action")?.unwrap_or_else(Button::default)),
            "server_links" => {
                dialog.action = exit_action(part)?;
                for label in self.dialogs.links.iter().flatten() {
                    let label = Some(TextAt::whole(label.as_ref().ok_or(NULL)?));
                    dialog.widgets.push(Widget::Button(Button { label, tooltip: None, action: Action::Link }));
                }
            }
            "dialog_list" => {
                others = self.others(part)?;
                dialog.action = exit_action(part)?;
            }
            "multi_action" => {
                let buttons = part.each("actions", Button::new)?.filter(|it| !it.is_empty()).ok_or(INVALID)?;
                dialog.widgets.extend(buttons.into_iter().map(Widget::Button));
                dialog.action = exit_action(part)?;
            }
            "confirmation" => {
                dialog.yes = Some(part.button("yes")?.ok_or(NULL)?);
                dialog.no = Some(part.button("no")?.ok_or(NULL)?);
            }
            _ => return Err(INVALID.into()),
        }
        Ok((dialog, others))
    }

    /// `fillDialogList`: dialogs in it, names of others, or the name of a tag with others
    fn others(&self, part: Part<'_>) -> Result<Vec<Other>, Error> {
        const NAME: &str = "dialogs";
        if let Some(others) = part.one_or_each(NAME, |it| Ok(Other::Here(it.path.into())))? {
            return Ok(others);
        }
        let names = match part.tag.text_tag(NAME) {
            Some(name) => std::slice::from_ref(name).iter().collect(),
            None => part.tag.list_of(NAME, TagKind::String).map(|it| java::strings(it).collect::<Vec<_>>()).ok_or(NULL)?,
        };
        let mut others = Vec::new();
        for name in names.into_iter().map(Text::to_utf8) {
            match name.strip_prefix('#') {
                Some(tag) => others.extend(self.dialogs.by_tag(tag)?),
                None => others.push(self.dialogs.by_name(&name)?),
            }
        }
        Ok(others.into_iter().map(Other::Of).collect())
    }
}

/// `fillDialogBase`
fn exit_action(part: Part<'_>) -> Result<Option<Button>, Error> {
    let action = part.button("exit_action")?;
    if part.tag.int_or("columns", 2) < 1 { Err(INVALID.into()) } else { Ok(action) }
}

impl Widget {
    /// `fillBodyWidget`
    fn body(part: Part<'_>) -> Result<Self, Error> {
        let tag = part.tag;
        match &*type_of(tag)? {
            "plain_message" => Ok(Self::Texts(vec![part.text("contents")])),
            "item" => {
                let item = tag.compound("item").ok_or(INVALID)?;
                let description = if tag.contains("description") {
                    let description = tag.compound("description").ok_or(NULL)?;
                    Some(part.with(&[Step::Name("description")], description, |it| it.text("contents")))
                } else {
                    None
                };
                check_size(tag, "width", 16, 256)?;
                check_size(tag, "height", 16, 256)?;
                Ok(Self::Item(ItemWidget {
                    id: item.text("id"),
                    count: item.int_or("count", 1),
                    description,
                    shows_tooltip: tag.boolean_or("show_tooltip", true),
                }))
            }
            _ => Err(INVALID.into()),
        }
    }
}

impl Button {
    fn new(part: Part<'_>) -> Result<Self, Error> {
        check_size(part.tag, "width", 150, 1024)?;
        let action = match part.tag.compound("action") {
            Some(it) => part.with(&[Step::Name("action")], it, |it| Action::new(TextAt::new(part.source, part.path, "action"), it.tag))?,
            None => Action::None,
        };
        Ok(Self { label: part.text("label"), tooltip: part.text("tooltip"), action })
    }

    /// `Button.DEFAULT`
    fn default() -> Self {
        let label = [("translate", Tag::String("gui.ok".into()))].into_iter().collect();
        Self { label: Some(TextAt::whole(&shared(Tag::Compound(label)))), tooltip: None, action: Action::None }
    }

    /// `clickEvent`: what a click on it does, with what is entered in its dialog
    pub(super) fn event(&self, widgets: &[Widget]) -> Result<Option<Shared>, Error> {
        let inputs = widgets.iter().filter_map(|it| if let Widget::Input(input) = it { Some(input) } else { None });
        let text = |text: &str| Tag::String(text.into());
        let event: Compound = match &self.action {
            Action::None => return Ok(None),
            Action::Event(place, copy) => {
                if let Some(event) = copy.get() {
                    return Ok(Some(Arc::clone(event)));
                }
                let mut event = compound(place.get()?)?;
                let action = event.remove("type").ok_or(NULL)?;
                event.put("action", action);
                return Ok(Some(Arc::clone(copy.get_or_init(|| shared(Tag::Compound(event))))));
            }
            Action::Link => [("action", text("open_url"))].into_iter().collect(),
            Action::Command(place) => {
                let template = Template::new(compound(place.get()?)?.text_tag("template").ok_or(NULL)?)?;
                [("action", text("run_command")), ("command", Tag::String(template.fill(inputs)?))].into_iter().collect()
            }
            Action::Custom(place) => {
                let tag = compound(place.get()?)?;
                let mut payload = tag.compound("additions").cloned().unwrap_or_default();
                for input in inputs {
                    let (name, value) = input.entry()?;
                    payload.put(name, value);
                }
                let id = tag.text_tag("id").cloned().ok_or(NULL)?;
                [("action", text("custom")), ("id", Tag::String(id)), ("payload", Tag::Compound(payload))].into_iter().collect()
            }
        };
        Ok(Some(shared(Tag::Compound(event))))
    }
}

impl Action {
    fn new(place: TextAt, tag: &Compound) -> Result<Self, Error> {
        Ok(match &*type_of(tag)? {
            it if CLICK_EVENTS.contains(&it) => Self::Event(place, OnceLock::new()),
            "dynamic/run_command" => {
                Template::new(tag.text_tag("template").ok_or(NULL)?)?;
                Self::Command(place)
            }
            "dynamic/custom" if tag.text_tag("id").is_some() => Self::Custom(place),
            _ => Self::None,
        })
    }
}

fn compound(tag: Tag) -> Result<Compound, Error> {
    if let Tag::Compound(it) = tag { Ok(it) } else { Err(NULL.into()) }
}
