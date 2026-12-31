//! Shows a dialog as a chest, and a text field in it as an anvil
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_21_6to1_21_5/provider/ChestDialogViewProvider.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_21_6to1_21_5/provider/DialogViewProvider.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_21_6to1_21_5/storage/ChestDialogStorage.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_21_6to1_21_5/task/ChestDialogViewTask.java

use super::dialog::{AfterAction, Builder, Button, Dialog, INVALID, ItemWidget, Widget};
use super::input::{Input, Value, fraction, number};
use super::parts::Parts;
use super::storage::{self, Dialogs, Shared, Step, TextAt, lock};
use super::text::{fix_style, split, translate, translate_number, translate_with};
use crate::connection::Of;
use crate::generated::v1_21_6_to_1_21_5::RULES;
use crate::item::components::{ITEM_NAME, LORE, TOOLTIP_DISPLAY1_21_5};
use crate::item::{Component, Data, Item};
use crate::java::{self, NULL, Tags};
use crate::key::strip_minecraft_namespace;
use crate::nbt::{Tag, Text};
use crate::packets::{clientbound_play_1_21_5 as to_client, serverbound_play_1_21_6 as to_server};
use crate::rewriter;
use crate::types::{CUSTOM_CLICK_ACTION_TAG, STRING, TRUSTED_TAG, VAR_INT, VarInt};
use crate::version_types::TYPES_1_21_5;
use crate::{Context, Error, State, Wrapper};

const SLOTS: i32 = 27;
/// Dialogs with more in them have pages of this size
const PAGE: i32 = 18;
const CHEST: i32 = 2;
const ANVIL: i32 = 8;
const WAITING_SLOT: i32 = 13;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Phase {
    Dialog,
    Anvil,
    Waiting,
}

/// A dialog that a player has seen. Java also knows a dialog to go back to and if the client may close this one, but never sets them.
pub(super) struct View {
    dialog: Dialog,
    container: i32,
    page: i32,
    yes: Option<i32>,
    no: Option<i32>,
    action: Option<i32>,
    phase: Option<Phase>,
    /// How long it waits for the server
    ticks: i32,
    can_close: bool,
    close_label: Option<Tag>,
    /// The widget that is written in
    text_input: Option<usize>,
}

/// The dialogs while one packet is handled. A step of it can go on with one that a step before has closed.
pub(super) struct Views<'a, 'b> {
    context: &'a mut Context<'b>,
    all: Vec<View>,
    open: Option<usize>,
}

impl<'a, 'b> Views<'a, 'b> {
    /// Does something with the dialog that is open, or that will be
    pub(super) fn with<R>(context: &'a mut Context<'b>, action: impl FnOnce(&mut Self) -> Result<R, Error>) -> Result<R, Error> {
        let all = Vec::from_iter(storage::of(context)?.open.take().map(|it| *it));
        let open = (!all.is_empty()).then_some(0);
        let mut views = Views { context, all, open };
        let result = action(&mut views)?;
        let Views { context, mut all, open } = views;
        let open = open.filter(|it| *it < all.len()).map(|it| Box::new(all.swap_remove(it)));
        if open.as_ref().is_some_and(|it| it.waits()) {
            context.start_ticks(Of::Backwards, tick, TICKS);
        } else {
            context.stop_ticks();
        }
        storage::of(context)?.open = open;
        Ok(result)
    }

    /// The same if there is one that is open. Most players never see any.
    pub(super) fn with_open<R: Default>(
        context: &'a mut Context<'b>,
        action: impl FnOnce(&mut Self) -> Result<R, Error>,
    ) -> Result<R, Error> {
        let is_open = context.known_storage::<Dialogs>().is_some_and(|it| it.open.is_some());
        if is_open { Self::with(context, action) } else { Ok(R::default()) }
    }

    fn view(&mut self, index: usize) -> Result<&mut View, Error> {
        self.all.get_mut(index).ok_or_else(|| NULL.into())
    }

    /// Java can't send dialogs while the client is configured, and does nothing
    fn is_configured(&self) -> bool {
        self.context.connection.client_state == State::Configuration
    }

    /// `openDialog` with `new Dialog`
    pub(super) fn open_from(&mut self, source: &Shared) -> Result<(), Error> {
        let dialog = Builder::new(storage::of(self.context)?).dialog(source, &[])?;
        self.open(dialog)
    }

    fn open(&mut self, dialog: Dialog) -> Result<(), Error> {
        if self.is_configured() {
            return Ok(());
        }
        let (container, page, ticks) = (0, 0, 0);
        let (yes, no, action, phase, close_label, text_input) = (None, None, None, None, None, None);
        let view = View { dialog, container, page, yes, no, action, phase, ticks, can_close: false, close_label, text_input };
        let index = self.all.len();
        self.all.push(view);
        self.open = Some(index);
        self.open_chest(index, Phase::Dialog)
    }

    /// `closeDialog`
    pub(super) fn close(&mut self) -> Result<(), Error> {
        if self.is_configured() {
            return Ok(());
        }
        let Some(open) = self.open.take() else { return Ok(()) };
        self.send_close(open)
    }

    fn send_close(&mut self, index: usize) -> Result<(), Error> {
        let mut packet = Wrapper::new(to_client::CONTAINER_CLOSE);
        packet.write(VAR_INT, self.view(index)?.container);
        self.context.send(packet)
    }

    fn set_phase(&mut self, index: usize, phase: Phase) -> Result<(), Error> {
        /// Ids that a server hardly uses. After the last one the first one comes twice.
        const FIRST_ID: i32 = 64;
        const LAST_ID: i32 = 126;
        if phase != Phase::Waiting {
            if self.view(index)?.phase.is_some() {
                self.send_close(index)?;
            }
            let used = &mut storage::of(self.context)?.used_containers;
            let id = FIRST_ID + *used;
            let id = if id > LAST_ID {
                *used = 0;
                FIRST_ID
            } else {
                *used += 1;
                id
            };
            let view = self.view(index)?;
            (view.container, view.text_input) = (id, None);
        }
        self.view(index)?.phase = Some(phase);
        Ok(())
    }

    fn send_open(&mut self, index: usize, kind: i32, title: Option<Tag>) -> Result<(), Error> {
        let mut packet = Wrapper::new(to_client::OPEN_SCREEN);
        packet.write(VAR_INT, self.view(index)?.container);
        packet.write(VAR_INT, kind);
        packet.write(TRUSTED_TAG, title);
        self.context.send(packet)
    }

    fn send_items(&mut self, index: usize, items: Vec<Item>) -> Result<(), Error> {
        let mut packet = Wrapper::new(to_client::CONTAINER_SET_CONTENT);
        packet.write(VAR_INT, self.view(index)?.container);
        packet.write(VAR_INT, 0); // Revision
        packet.write(&TYPES_1_21_5.items, items);
        packet.write(&TYPES_1_21_5.item, Item::default());
        self.context.send(packet)
    }

    fn open_chest(&mut self, index: usize, phase: Phase) -> Result<(), Error> {
        self.set_phase(index, phase)?;
        let title = self.view(index)?.dialog.title.clone();
        let title = show(self.context, title.as_ref())?;
        self.send_open(index, CHEST, title)?;
        self.update(index)
    }

    /// `updateDialog`
    fn update(&mut self, index: usize) -> Result<(), Error> {
        let view = self.all.get_mut(index).ok_or(NULL)?;
        let items = view.items(self.context)?;
        self.send_items(index, items)
    }

    fn open_anvil(&mut self, index: usize, title: &str, value: Option<Text>, text_input: Option<usize>) -> Result<(), Error> {
        self.set_phase(index, Phase::Anvil)?;
        self.send_open(index, ANVIL, Some(translate(title)))?;
        let what = if text_input.is_some() { "§9Left click/close: §6Set text" } else { "§9Left click: §6Close" };
        let item = item_with("minecraft:paper", Some(&translate(value.ok_or(NULL)?)), &[translate(what)])?;
        self.view(index)?.text_input = text_input;
        self.send_items(index, vec![item])
    }

    /// The server or the player wants another dialog
    // Partly from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_21_6to1_21_5/storage/ClickEvents.java
    pub(super) fn handle_event(&mut self, event: &Shared) -> Result<(), Error> {
        enum Shown {
            Here,
            Named(Shared),
        }

        let (id, payload, shown) = {
            let tag = lock(event);
            let tag = tag.as_compound().ok_or(NULL)?;
            match strip_minecraft_namespace(&tag.text("action").ok_or(NULL)?) {
                "show_dialog" if tag.compound("dialog").is_some() => (None, None, Some(Shown::Here)),
                "show_dialog" => {
                    let name = tag.text("dialog").ok_or(NULL)?;
                    // Java takes a namespace away twice
                    let dialog = storage::of(self.context)?.by_name(strip_minecraft_namespace(&name))?;
                    (None, None, Some(Shown::Named(dialog)))
                }
                "custom" => (tag.text("id"), tag.compound("payload").cloned(), None),
                _ => return Ok(()),
            }
        };
        if let Some(shown) = shown {
            let mut builder = Builder::new(storage::of(self.context)?);
            let dialog = match &shown {
                Shown::Here => builder.dialog(event, &[Step::Name("dialog")])?,
                Shown::Named(dialog) => builder.dialog(dialog, &[])?,
            };
            return self.open(dialog);
        }
        let mut packet = Wrapper::new(to_server::CUSTOM_CLICK_ACTION);
        packet.write(STRING, id.ok_or(NULL)?);
        packet.write(CUSTOM_CLICK_ACTION_TAG, payload.map(Tag::Compound));
        self.context.send_to_server(packet)
    }

    /// `clickButton` with a button of the view, which doesn't have to be the one that is open
    fn click_button(&mut self, of: usize, after_action: AfterAction, button: impl FnOnce(&Dialog) -> Option<&Button>) -> Result<(), Error> {
        let open = self.open;
        match after_action {
            AfterAction::Close => self.close()?,
            AfterAction::None => {}
            AfterAction::WaitForResponse => self.set_phase(open.ok_or(NULL)?, Phase::Waiting)?,
        }

        let dialog = &self.view(of)?.dialog;
        match button(dialog).map(|it| it.event(&dialog.widgets)).transpose()?.flatten() {
            Some(event) => self.click_event(open, &event),
            None => Ok(()),
        }
    }

    fn click_event(&mut self, open: Option<usize>, event: &Shared) -> Result<(), Error> {
        let (action, value) = {
            let tag = lock(event);
            let tag = tag.as_compound().ok_or(NULL)?;
            let action = tag.text("action").ok_or(NULL)?;
            let value = match strip_minecraft_namespace(&action) {
                "open_url" => tag.text_tag("url"),
                "run_command" => tag.text_tag("command"),
                "copy_to_clipboard" => tag.text_tag("value"),
                _ => None,
            };
            (action, value.cloned())
        };
        match strip_minecraft_namespace(&action) {
            // Nobody can open an address or change the clipboard for the client, but it can be copied from an anvil
            "open_url" => self.open_anvil(open.ok_or(NULL)?, "Open URL", value, None)?,
            "copy_to_clipboard" => self.open_anvil(open.ok_or(NULL)?, "Copy to clipboard", value, None)?,
            "run_command" => {
                let command = value.ok_or(NULL)?.to_utf8().into_owned();
                let mut packet = Wrapper::new(to_server::CHAT_COMMAND);
                packet.write(STRING, command.strip_prefix('/').unwrap_or(&command).into());
                self.context.send_to_server(packet)?;
            }
            _ => {}
        }
        self.handle_event(event)
    }

    /// `clickDialog`: whether the click was for a dialog
    pub(super) fn click(&mut self, container: i32, slot: i16, button: i8, mode: i32) -> Result<bool, Error> {
        let Some(open) = self.open else { return Ok(false) };
        let view = self.view(open)?;
        if view.container != container {
            return Ok(false);
        }
        let mut slot = i32::from(slot);
        if mode != 0 || !(0..SLOTS).contains(&slot) {
            self.update(open)?;
            return Ok(true);
        }
        match view.phase {
            Some(Phase::Anvil) => {
                self.open_chest(open, Phase::Dialog)?;
                return Ok(true);
            }
            Some(Phase::Waiting) => {
                if view.can_close && view.action == Some(slot) {
                    self.close()?
                } else {
                    self.update(open)?
                }
                return Ok(true);
            }
            _ => {}
        }

        if slot == SLOTS - 1 {
            // There are always two pages, however much is on them
            view.page = match button {
                0 => 1,
                1 => 0,
                _ => view.page,
            };
        }
        slot += view.page * PAGE;
        self.click_widget(open, java::index(slot)?, button)?;

        let view = self.view(open)?;
        let after_action = view.dialog.after_action;
        let [yes, no, action] = [view.yes, view.no, view.action].map(|it| it == Some(slot));
        if yes {
            self.click_button(open, after_action, |it| it.yes.as_ref())?;
        }
        if no {
            self.click_button(open, after_action, |it| it.no.as_ref())?;
        }
        if action {
            self.click_button(open, after_action, |it| it.action.as_ref())?;
        }
        if self.open == Some(open) && self.view(open)?.phase == Some(Phase::Dialog) {
            self.update(open)?;
        }
        Ok(true)
    }

    fn click_widget(&mut self, open: usize, slot: usize, button: i8) -> Result<(), Error> {
        let view = self.view(open)?;
        let after_action = view.dialog.after_action;
        match view.dialog.widgets.get_mut(slot) {
            Some(Widget::Input(Input { value: Value::Text { value, .. }, .. })) => {
                let value = value.clone();
                self.open_anvil(open, "§7Edit text", Some(value), Some(slot))
            }
            Some(Widget::Input(input)) => {
                input.click(button);
                Ok(())
            }
            Some(Widget::Button(_)) => self.click_button(open, after_action, |it| match it.widgets.get(slot) {
                Some(Widget::Button(it)) => Some(it),
                _ => None,
            }),
            Some(widget @ Widget::Dialog(_)) => {
                // Nobody sees the other one again
                let Widget::Dialog(dialog) = std::mem::replace(widget, Widget::Texts(Vec::new())) else { return Err(NULL.into()) };
                self.close()?;
                self.open(*dialog)
            }
            Some(Widget::Texts(_) | Widget::Item(_)) | None => Ok(()),
        }
    }

    /// The client wants to close a window: whether it was a dialog
    pub(super) fn close_by_client(&mut self) -> Result<bool, Error> {
        let Some(open) = self.open else { return Ok(false) };
        let view = self.view(open)?;
        match view.phase {
            Some(Phase::Waiting) if !view.can_close => self.open_chest(open, Phase::Waiting)?,
            Some(Phase::Dialog) if view.dialog.can_close_with_escape => {
                self.click_button(open, AfterAction::Close, |it| it.action.as_ref())?;
            }
            _ => self.open_chest(open, Phase::Dialog)?,
        }
        Ok(true)
    }

    pub(super) fn is_anvil(&mut self) -> Result<bool, Error> {
        self.open.map_or(Ok(false), |it| Ok(self.view(it)?.phase == Some(Phase::Anvil)))
    }

    /// `updateAnvilText`
    pub(super) fn enter(&mut self, text: &str) -> Result<(), Error> {
        let view = self.view(self.open.ok_or(NULL)?)?;
        let widget = view.text_input.and_then(|it| view.dialog.widgets.get_mut(it));
        if let (Some(Widget::Input(input)), false) = (widget, text.is_empty()) {
            input.enter(text);
        }
        Ok(())
    }

    fn tick(&mut self) -> Result<(), Error> {
        let Some(open) = self.open else { return Ok(()) };
        let view = self.view(open)?;
        if view.waits() {
            let second = view.ticks / TICKS;
            view.ticks += 1;
            view.can_close = second >= 1;
            view.close_label = Some(match second {
                0 => translate(""),
                1..=4 => translate_number("gui.waitingForResponse.button.inactive", LAST_SECOND - second)?,
                _ => translate("gui.back"),
            });
            self.update(open)?;
        }
        Ok(())
    }
}

/// Java looks every second for dialogs that wait, but counts what it does as if that were every tick
const TICKS: i32 = 20;
const LAST_SECOND: i32 = 5;

/// A tick of the game for a dialog that waits for the server
fn tick(context: &mut Context<'_>) -> Result<(), Error> {
    Views::with_open(context, Views::tick)
}

/// `handleTag`
fn show(context: &mut Context<'_>, text: Option<&TextAt>) -> Result<Option<Tag>, Error> {
    text.map(|it| it.show(context)).transpose()
}

/// `createItem`
fn item(name: &str, title: Option<&Tag>) -> Result<Item, Error> {
    let mut item = Item::default();
    (item.id, item.amount) = (java::mapped_id_of(RULES.data().items.as_ref(), name)?, 1);
    let mut bytes = Vec::new();
    match title {
        Some(title) => title.write(&mut bytes)?,
        None => bytes.push(0),
    }
    set(&mut item, &ITEM_NAME, bytes);
    Ok(item)
}

fn item_with(name: &str, title: Option<&Tag>, lore: &[Tag]) -> Result<Item, Error> {
    let mut item = item(name, title)?;
    set_lore(&mut item, lore)?;
    Ok(item)
}

fn set(item: &mut Item, kind: &'static Component, bytes: Vec<u8>) {
    item.components.set(kind, Data::Bytes(bytes), rewriter::item::lookup(RULES, true));
}

fn set_lore(item: &mut Item, lore: &[Tag]) -> Result<(), Error> {
    let mut bytes = Vec::new();
    VarInt::put(&mut bytes, i32::try_from(lore.len()).map_err(|_| INVALID)?);
    lore.iter().try_for_each(|it| it.write(&mut bytes))?;
    set(item, &LORE, bytes);
    Ok(())
}

impl View {
    fn waits(&self) -> bool {
        self.phase == Some(Phase::Waiting) && self.ticks < (LAST_SECOND + 1) * TICKS
    }

    /// `getItems`
    fn items(&mut self, context: &mut Context<'_>) -> Result<Vec<Item>, Error> {
        fn put(items: &mut [Item], slot: i32, item: Item) -> Result<(), Error> {
            *java::at_mut(items, slot)? = item;
            Ok(())
        }

        let mut items = vec![Item::default(); SLOTS as usize];
        (self.yes, self.no, self.action) = (None, None, None);
        if self.phase == Some(Phase::Waiting) {
            self.action = Some(WAITING_SLOT);
            put(&mut items, WAITING_SLOT, item("minecraft:oak_button", self.close_label.as_ref())?)?;
            return Ok(items);
        }

        let dialog = &self.dialog;
        let has_pages = dialog.widgets.len() > PAGE as usize;
        let begin = if has_pages { (self.page * PAGE) as usize } else { 0 };
        for (slot, widget) in items.iter_mut().zip(dialog.widgets.iter().skip(begin).take(PAGE as usize)) {
            *slot = widget.item(context)?;
        }
        if has_pages {
            let lore = ["§9Left click: §6Go to next page", "§9Right click: §6Go to previous page"].map(translate);
            put(&mut items, SLOTS - 1, item_with("minecraft:arrow", Some(&translate("§9§lPage navigation")), &lore)?)?;
        }

        let [yes, no, action] = if dialog.widgets.is_empty() { [11, 15, 13] } else { [SLOTS - 7, SLOTS - 3, SLOTS - 9] };
        if let (Some(yes_button), Some(no_button)) = (&dialog.yes, &dialog.no) {
            (self.yes, self.no) = (Some(yes), Some(no));
            put(&mut items, yes, yes_button.item(context)?)?;
            put(&mut items, no, no_button.item(context)?)?;
        }
        if let Some(button) = &dialog.action {
            self.action = Some(action);
            put(&mut items, action, button.item(context)?)?;
        }
        Ok(items)
    }
}

impl Button {
    /// `createActionButtonItem`
    fn item(&self, context: &mut Context<'_>) -> Result<Item, Error> {
        let label = show(context, self.label.as_ref())?;
        match show(context, self.tooltip.as_ref())? {
            Some(tooltip) => item_with("minecraft:oak_button", label.as_ref(), &[tooltip]),
            None => item("minecraft:oak_button", label.as_ref()),
        }
    }
}

impl Widget {
    /// `getItem`
    fn item(&self, context: &mut Context<'_>) -> Result<Item, Error> {
        match self {
            Self::Texts(texts) => {
                let (mut lines, mut parts) = (Vec::new(), Parts::default());
                for text in texts {
                    for line in split(&fix_style(&parts.take(text.as_ref().ok_or(NULL)?)?)?)? {
                        lines.push(parts.show(context, line)?);
                    }
                }
                parts.end(&mut lines)?;
                let (first, lore) = lines.split_first().ok_or(NULL)?;
                item_with("minecraft:paper", Some(first), lore)
            }
            Self::Item(it) => it.item(context),
            Self::Input(it) => it.item(context),
            // Its tooltip isn't there
            Self::Button(it) => item("minecraft:oak_button", show(context, it.label.as_ref())?.as_ref()),
            Self::Dialog(it) => {
                let title = show(context, it.external_title.as_ref().or(it.title.as_ref()))?;
                item("minecraft:command_block", title.as_ref())
            }
        }
    }
}

impl ItemWidget {
    /// `getItemWidget`: an item without its components
    fn item(&self, context: &mut Context<'_>) -> Result<Item, Error> {
        let id = self.id.as_deref().ok_or(NULL)?;
        let mut item = item(id, Some(&translate(strip_minecraft_namespace(id))))?;
        item.amount = self.count;
        if let Some(description) = &self.description {
            let mut parts = Parts::default();
            let description = fix_style(&parts.take(description.as_ref().ok_or(NULL)?)?)?;
            let mut lore = [parts.show(context, description)?];
            parts.end(&mut lore)?;
            set_lore(&mut item, &lore)?;
        }
        if !self.shows_tooltip {
            set(&mut item, &TOOLTIP_DISPLAY1_21_5, vec![1, 0]);
        }
        Ok(item)
    }
}

impl Input {
    fn item(&self, context: &mut Context<'_>) -> Result<Item, Error> {
        let label = self.label.as_ref();
        let mut parts = Parts::default();
        match &self.value {
            Value::Boolean { value, .. } => {
                let dye = if *value { "minecraft:lime_dye" } else { "minecraft:gray_dye" };
                let hint = translate("§9Left click: §6Toggle value");
                let label = label.ok_or(NULL)?;
                let mut lines = split(&parts.take(label)?)?.into_iter();
                let mut first = lines.next().ok_or(NULL)?;
                if lines.len() == 0 {
                    return item_with(dye, Some(&label.show(context)?), &[hint]);
                }
                let mut lore = Vec::new();
                for line in lines {
                    lore.push(parts.show(context, fix_style(&line)?)?);
                }
                lore.push(hint);
                first = parts.show(context, first)?;
                parts.end(lore.iter_mut().chain([&mut first]))?;
                item_with(dye, Some(&first), &lore)
            }
            Value::Number { label_format, start, end, step, value } => {
                let label = parts.take(label.ok_or(NULL)?)?;
                let name = translate_with(label_format.clone(), &[&label, &translate(number(*value))])?;
                let mut name = parts.show(context, name)?;
                parts.end([&mut name])?;
                let [start, end, step] = [start, end, step].map(|it| fraction(*it));
                let lore = [
                    format!("§9Left click: §6Increase value by {step}"),
                    format!("§9Right click: §6Decrease value by {step}"),
                    format!("§7(Value between §a{start} §7and §a{end}§7)"),
                ];
                item_with("minecraft:clock", Some(&name), &lore.map(translate))
            }
            Value::Option { options, value } => {
                let option = options.get(*value).ok_or(NULL)?;
                let id = || option.id.clone().map(Tag::String).ok_or(NULL);
                // A text that the server has sent stays changed, one that is put together here is made each time
                let name = match (label, &option.display) {
                    (Some(label), display) => {
                        let label = parts.take(label)?;
                        let display = display.as_ref().map_or_else(|| Ok(id()?), |it| parts.take(it))?;
                        let mut name = parts.show(context, translate_with("options.generic_value", &[&label, &display])?)?;
                        parts.end([&mut name])?;
                        name
                    }
                    (None, Some(display)) => display.show(context)?,
                    (None, None) => id()?,
                };
                let lore = ["§9Left click: §6Go to next option", "§9Right click: §6Go to previous option"].map(translate);
                item_with("minecraft:bookshelf", Some(&name), &lore)
            }
            Value::Text { value, .. } => {
                let value = Text::from_utf16("§7Current value: §a".encode_utf16().chain(value.units()));
                let value = translate(value);
                match show(context, label)? {
                    Some(label) => item_with("minecraft:writable_book", Some(&label), &[value, translate("§9Left click: §6Edit text")]),
                    None => item("minecraft:writable_book", Some(&value)),
                }
            }
        }
    }
}
