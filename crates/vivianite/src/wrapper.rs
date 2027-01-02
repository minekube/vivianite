use crate::item::Item;
use crate::types::{AsType, Named, REMAINING_BYTES, RemainingBytes, Type, TypeRef, VarInt};
use crate::value::Stored;
use crate::{Error, ErrorKind, Input, PacketType, State, Value};
use std::any::TypeId;
use std::collections::VecDeque;

/// Where a packet keeps its values. A connection uses the same one for each packet, so that numbers need no allocation.
#[derive(Default)]
pub(crate) struct Buffers {
    written: VecDeque<Entry>,
    unread: VecDeque<Entry>,
}

impl Buffers {
    /// Few packets have more values, and what they needed doesn't have to stay
    const KEPT: usize = 16;

    fn clear(&mut self) {
        for values in [&mut self.written, &mut self.unread] {
            values.clear();
            values.shrink_to(Self::KEPT);
        }
    }
}

/// Values that a step keeps as bytes and puts into a packet again. The next step reads out of them what it wants, as it would have
/// done if each value had been written on its own.
pub(crate) const ENCODED: &Named<RemainingBytes> = {
    static IT: Named<RemainingBytes> = Named::new("ENCODED", RemainingBytes::ANY);
    &IT
};

enum Next<T> {
    /// From bytes
    Read(T),
    /// As a value of the step before
    Written(Entry),
}

struct Entry {
    of_type: TypeRef,
    value: Value,
    /// How much of [`ENCODED`] was read
    position: usize,
}

impl Entry {
    fn new<T: AsType>(of_type: &T, value: <T::Type as Type>::Value) -> Self {
        Self { of_type: of_type.to_ref(), value: value.into_value(), position: 0 }
    }

    /// The bytes of [`ENCODED`] that nobody has read
    fn encoded(&self) -> Result<&[u8], Error> {
        let bytes: Option<&Vec<u8>> = Stored::as_ref(&self.value);
        bytes.and_then(|it| it.get(self.position..)).ok_or_else(|| ErrorKind::WrongType { found: "another value" }.into())
    }
}

/// A packet on its way through the steps.
///
/// A step reads values and writes them, or lets them pass, which is both. What it has written is what the next step reads. What
/// no step reads stays bytes and is copied at the end.
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocol/packet/PacketWrapperImpl.java
pub struct Wrapper<'a> {
    id: i32,
    packet_type: Option<PacketType>,
    /// In which state it has come, for one whose type nobody says
    came_in: Option<State>,
    input: Input<'a>,
    written: VecDeque<Entry>,
    /// What the step before has written and this one has not read yet. The input comes after it.
    unread: VecDeque<Entry>,
    /// What was read last while nothing is written
    dropped: [Value; 2],
    reads_only: bool,
    cancelled: bool,
    /// What is sent right behind this packet, and the steps that do so
    followers: Vec<(usize, Wrapper<'static>)>,
}

impl Wrapper<'static> {
    /// A packet whose content is known already
    pub(crate) fn with_contents(packet_type: PacketType, contents: &'static [u8]) -> Self {
        let mut wrapper = Self::from_input(0, Input::new(contents, Input::CLIENTBOUND_DEPTH));
        wrapper.set_packet_type(packet_type);
        wrapper
    }

    /// Leaves a cancelled one in its place
    pub(crate) fn take(&mut self) -> Self {
        let mut cancelled = Self::from_input(self.id, Input::new(&[], Input::CLIENTBOUND_DEPTH));
        cancelled.cancel();
        std::mem::replace(self, cancelled)
    }
}

impl<'a> Wrapper<'a> {
    pub(crate) fn from_input(id: i32, input: Input<'a>) -> Self {
        Self::with_buffers(id, input, Buffers::default())
    }

    pub(crate) fn with_buffers(id: i32, input: Input<'a>, buffers: Buffers) -> Self {
        let Buffers { written, unread } = buffers;
        Self {
            id,
            packet_type: None,
            came_in: None,
            input,
            written,
            unread,
            dropped: [Value::Nothing, Value::Nothing],
            reads_only: false,
            cancelled: false,
            followers: Vec::new(),
        }
    }

    pub(crate) fn into_buffers(self) -> Buffers {
        let mut buffers = Buffers { written: self.written, unread: self.unread };
        buffers.clear();
        buffers
    }

    /// An empty packet, `PacketWrapper.create`
    pub fn new(packet_type: PacketType) -> Wrapper<'static> {
        let mut wrapper = Wrapper::from_input(0, Input::new(&[], Input::CLIENTBOUND_DEPTH));
        wrapper.set_packet_type(packet_type);
        wrapper
    }

    pub fn id(&self) -> i32 {
        self.id
    }

    pub fn packet_type(&self) -> Option<PacketType> {
        self.packet_type
    }

    /// Makes another packet of it. The values stay.
    pub fn set_packet_type(&mut self, packet_type: PacketType) {
        self.id = packet_type.id.into();
        self.packet_type = Some(packet_type);
    }

    pub(crate) fn set_id(&mut self, id: i32) {
        self.id = id;
        self.packet_type = None;
    }

    /// The state that this packet belongs to, if it is known. The one of the connection can have changed since it came.
    pub(crate) fn state(&self) -> Option<State> {
        self.packet_type.map(|it| it.state).or(self.came_in)
    }

    pub(crate) fn came_in(&mut self, state: State) {
        self.came_in = Some(state);
    }

    pub fn cancel(&mut self) {
        self.cancelled = true;
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled
    }

    pub fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }

    /// Sends another packet right behind this one, through the steps after `step`, also if this one is cancelled: `sendAfter`.
    /// Later steps only know this packet, so theirs come before those of earlier steps.
    pub(crate) fn add_follower(&mut self, step: usize, follower: Wrapper<'static>) {
        let place = self.followers.iter().take_while(|it| it.0 == step).count();
        self.followers.insert(place, (step, follower));
    }

    pub(crate) fn has_followers(&self) -> bool {
        !self.followers.is_empty()
    }

    pub(crate) fn take_followers(&mut self) -> Vec<(usize, Wrapper<'static>)> {
        std::mem::take(&mut self.followers)
    }

    /// The next value, from what the step before has written or from the input
    fn next<T: AsType>(&mut self, of_type: &T) -> Result<Next<<T::Type as Type>::Value>, Error> {
        let read = |input: &mut Input<'_>| of_type.named().read(input).map_err(|it| it.of_type(name(of_type)));
        let Some(mut entry) = self.unread.pop_front() else { return read(&mut self.input).map(Next::Read) };
        if !entry.of_type.is(ENCODED) {
            check(&entry, of_type)?;
            let wanted = of_type.to_ref().output();
            if entry.of_type.output() != wanted {
                entry = Entry { of_type: of_type.to_ref(), value: Item::convert(entry.value, wanted), position: 0 };
            }
            return Ok(Next::Written(entry));
        }
        let bytes = entry.encoded()?;
        let mut input = Input::new(bytes, Input::CLIENTBOUND_DEPTH);
        let value = read(&mut input)?;
        let is_left = input.remaining() > 0;
        entry.position += input.position();
        if is_left {
            self.unread.push_front(entry);
        }
        Ok(Next::Read(value))
    }

    /// Takes the next value out of the packet
    pub fn read<T: AsType>(&mut self, of_type: T) -> Result<<T::Type as Type>::Value, Error> {
        match self.next(&of_type)? {
            Next::Read(value) => Ok(value),
            Next::Written(entry) => Stored::from_value(entry.value).ok_or_else(|| wrong_type(&entry.of_type, &of_type)),
        }
    }

    /// Adds a value to what the packet will have after this step
    pub fn write<T: AsType>(&mut self, of_type: T, value: <T::Type as Type>::Value) {
        if !self.reads_only {
            self.written.push_back(Entry::new(&of_type, value));
        }
    }

    /// Reads the next value and writes it again. It can still be changed through what this returns.
    pub fn passthrough<T: AsType>(&mut self, of_type: T) -> Result<&mut <T::Type as Type>::Value, Error> {
        let entry = match self.next(&of_type)? {
            Next::Read(value) => Entry::new(&of_type, value),
            Next::Written(entry) => entry,
        };
        let value = if self.reads_only {
            self.dropped[0] = entry.value;
            self.dropped.first_mut()
        } else {
            self.written.push_back(entry);
            self.written.back_mut().map(|it| &mut it.value)
        };
        value.and_then(Stored::as_mut).ok_or_else(|| ErrorKind::WrongType { found: "another value" }.into())
    }

    /// Reads the next two values and writes them again, where both can still be changed
    #[expect(clippy::type_complexity)]
    pub(crate) fn passthrough_both<A: AsType, B: AsType>(
        &mut self,
        first: A,
        second: B,
    ) -> Result<(&mut <A::Type as Type>::Value, &mut <B::Type as Type>::Value), Error> {
        self.passthrough(first)?;
        self.dropped.swap(0, 1);
        self.passthrough(second)?;
        let wrong = || ErrorKind::WrongType { found: "another value" };
        let (a, b) = if self.reads_only {
            let [b, a] = &mut self.dropped;
            (a, b)
        } else {
            let mut last = self.written.iter_mut().rev();
            let b = last.next().ok_or_else(wrong)?;
            (&mut last.next().ok_or_else(wrong)?.value, &mut b.value)
        };
        Ok((Stored::as_mut(a).ok_or_else(wrong)?, Stored::as_mut(b).ok_or_else(wrong)?))
    }

    /// The same, for a value that is needed after others have passed: [`Self::at`] finds it again
    pub(crate) fn passthrough_place<T: AsType>(&mut self, of_type: T) -> Result<usize, Error> {
        self.passthrough(of_type)?;
        // Where nothing is written it would be gone
        if self.reads_only { Err(ErrorKind::WrongType { found: "nothing" }.into()) } else { Ok(self.written.len().saturating_sub(1)) }
    }

    pub(crate) fn at<T: AsType>(&mut self, _: T, place: usize) -> Result<&mut <T::Type as Type>::Value, Error> {
        let value = self.written.get_mut(place).and_then(|it| Stored::as_mut(&mut it.value));
        value.ok_or_else(|| ErrorKind::WrongType { found: "another value" }.into())
    }

    /// Reads with one type and writes with another one that has the same values
    pub fn passthrough_and_map<T: AsType, M: AsType>(&mut self, of_type: T, mapped: M) -> Result<&mut <M::Type as Type>::Value, Error>
    where
        T::Type: Type<Value = <M::Type as Type>::Value>,
    {
        let value = self.read(of_type)?;
        let mut value = value.into_value();
        let place = if self.reads_only {
            self.dropped[0] = std::mem::take(&mut value);
            self.dropped.first_mut()
        } else {
            self.written.push_back(Entry { of_type: mapped.to_ref(), value, position: 0 });
            self.written.back_mut().map(|it| &mut it.value)
        };
        place.and_then(Stored::as_mut).ok_or_else(|| ErrorKind::WrongType { found: "another value" }.into())
    }

    /// Everything that is left passes, unread values and bytes
    pub fn passthrough_all(&mut self) -> Result<(), Error> {
        self.written.append(&mut self.unread);
        if self.input.remaining() > 0 {
            self.passthrough(REMAINING_BYTES)?;
        }
        Ok(())
    }

    /// The value at `index` among those that were written with exactly this type
    pub fn get<T: AsType>(&self, of_type: T, index: usize) -> Result<&<T::Type as Type>::Value, Error> {
        let mut entries = self.written.iter().filter(|it| it.of_type.is(of_type.named()));
        let entry = entries.nth(index).ok_or_else(|| missing(&of_type, index))?;
        Stored::as_ref(&entry.value).ok_or_else(|| wrong_type(&entry.of_type, &of_type))
    }

    pub fn get_mut<T: AsType>(&mut self, of_type: T, index: usize) -> Result<&mut <T::Type as Type>::Value, Error> {
        let mut entries = self.written.iter_mut().filter(|it| it.of_type.is(of_type.named()));
        let entry = entries.nth(index).ok_or_else(|| missing(&of_type, index))?;
        Stored::as_mut(&mut entry.value).ok_or_else(|| ErrorKind::WrongType { found: "another value" }.into())
    }

    pub fn set<T: AsType>(&mut self, of_type: T, index: usize, value: <T::Type as Type>::Value) -> Result<(), Error> {
        self.get_mut(of_type, index).map(|it| *it = value)
    }

    /// Whether this many values and one more were written with exactly this type
    pub fn is<T: AsType>(&self, of_type: T, index: usize) -> bool {
        self.written.iter().filter(|it| it.of_type.is(of_type.named())).nth(index).is_some()
    }

    /// Whether an unread value of this kind is left. Bytes that no step has read don't count.
    pub fn is_readable<T: AsType>(&self, of_type: T, index: usize) -> bool {
        let base = of_type.named().base();
        self.unread.iter().filter(|it| it.of_type.base() == base).nth(index).is_some()
    }

    /// What was written can be read, and then what was not read yet
    pub fn reset_reader(&mut self) {
        if self.unread.is_empty() {
            std::mem::swap(&mut self.written, &mut self.unread);
        } else {
            self.rewind_reader(self.written.len());
        }
    }

    /// The last `values` that were written can be read again
    pub fn rewind_reader(&mut self, values: usize) {
        if self.reads_only {
            return;
        }
        for _ in 0..values {
            let Some(entry) = self.written.pop_back() else { break };
            self.unread.push_front(entry);
        }
    }

    /// Forgets what was not read
    pub fn clear_input(&mut self) {
        self.input = Input::new(&[], Input::CLIENTBOUND_DEPTH);
        self.unread.clear();
    }

    pub fn clear(&mut self) {
        self.clear_input();
        self.written.clear();
    }

    /// Within `action` values are read, but nothing is written
    pub fn reads_only<R>(&mut self, action: impl FnOnce(&mut Self) -> R) -> R {
        let before = std::mem::replace(&mut self.reads_only, true);
        let result = action(self);
        self.reads_only = before;
        result
    }

    /// Values are written again, whatever [`Self::reads_only`] this is in: `setAllActionsRead(false)`
    pub(crate) fn writes_again(&mut self) {
        self.reads_only = false;
    }

    /// Whether nothing but the id can have changed
    pub(crate) fn is_untouched(&self) -> bool {
        self.input.position() == 0 && self.written.is_empty() && self.unread.is_empty()
    }

    pub(crate) fn input(&self) -> &Input<'a> {
        &self.input
    }

    /// The id, all values, and the bytes that no step has read
    pub(crate) fn write_to(&self, output: &mut Vec<u8>) -> Result<(), Error> {
        VarInt::put(output, self.id);
        self.write_body(output)
    }

    /// The same without the id
    pub(crate) fn write_body(&self, output: &mut Vec<u8>) -> Result<(), Error> {
        for entry in self.written.iter().chain(&self.unread) {
            if entry.of_type.is(ENCODED) {
                output.extend_from_slice(entry.encoded()?);
                continue;
            }
            entry.of_type.write_value(output, &entry.value).map_err(|it| it.of_type(entry.of_type.name()))?;
        }
        output.extend_from_slice(self.input.rest());
        Ok(())
    }
}

fn name<T: AsType>(of_type: &T) -> &'static str {
    of_type.to_ref().name()
}

#[cold]
fn missing<T: AsType>(of_type: &T, index: usize) -> Error {
    Error::from(ErrorKind::NoSuchValue { index }).of_type(name(of_type))
}

#[cold]
fn wrong_type<T: AsType>(found: &TypeRef, wanted: &T) -> Error {
    Error::from(ErrorKind::WrongType { found: found.name() }).of_type(name(wanted))
}

fn check<T: AsType>(entry: &Entry, wanted: &T) -> Result<(), Error> {
    let found = &entry.of_type;
    let is_same = |one: TypeId, other: TypeId| {
        one == other || [TypeId::of::<Item>(), TypeId::of::<Option<Item>>()].iter().all(|it| [one, other].contains(it))
    };
    if found.is(wanted.named()) || (found.base() == wanted.named().base() && is_same(found.output(), wanted.to_ref().output())) {
        return Ok(());
    }
    Err(wrong_type(found, wanted))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packets::clientbound_login::KEY;
    use crate::types::{INT, Named, STRING, Text, VAR_INT};

    #[test]
    fn encoded_values_are_read_one_by_one() {
        let mut wrapper = Wrapper::from_input(0, Input::new(&[5], Input::CLIENTBOUND_DEPTH));
        wrapper.write(ENCODED, vec![1, 0, 0, 0, 2, 1, b'a']);
        wrapper.reset_reader();
        assert_eq!(wrapper.read(VAR_INT).ok(), Some(1));
        assert_eq!(wrapper.passthrough(INT).ok().copied(), Some(2));
        assert_eq!(bytes(&wrapper), [0, 0, 0, 0, 2, 1, b'a', 5]);
        assert_eq!(wrapper.read(STRING).ok().as_deref(), Some("a"));
        assert_eq!(wrapper.read(VAR_INT).ok(), Some(5));
    }

    fn bytes(wrapper: &Wrapper<'_>) -> Vec<u8> {
        let mut output = Vec::new();
        wrapper.write_to(&mut output).unwrap();
        output
    }

    #[test]
    fn values_travel_without_being_written_in_between() {
        let mut packet = Wrapper::from_input(7, Input::new(&[5, 1, b'a', 9, 9], 128));
        let number = *packet.passthrough(VAR_INT).unwrap();
        packet.write(INT, number * 2);
        packet.reset_reader();
        // The next step reads one of them and adds another
        assert_eq!(packet.read(VAR_INT).unwrap(), 5);
        packet.write(VAR_INT, 300);
        packet.reset_reader();
        *packet.passthrough(VAR_INT).unwrap() += 1;
        *packet.passthrough(INT).unwrap() += 1;
        packet.passthrough(STRING).unwrap().push('b');
        assert_eq!(bytes(&packet), [7, 0xAD, 2, 0, 0, 0, 11, 2, b'a', b'b', 9, 9]);
    }

    #[test]
    fn another_type_can_read_a_value_only_if_it_has_the_same_class() {
        static SHORT_TEXT: Named<Text> = Named::new("a short text", Text::with_max(16));
        let mut packet = Wrapper::new(KEY);
        packet.write(STRING, "a".into());
        packet.write(VAR_INT, 1);
        packet.reset_reader();
        assert_eq!(packet.read(&SHORT_TEXT).unwrap(), "a");
        assert_eq!(packet.read(INT).unwrap_err().kind(), &ErrorKind::WrongType { found: "VAR_INT" });
    }

    #[test]
    fn values_are_found_by_the_identity_of_their_type() {
        static OTHER: Named<Text> = Named::new("STRING", Text::MAX);
        let mut packet = Wrapper::new(KEY);
        packet.write(&OTHER, "other".into());
        packet.write(STRING, "a".into());
        assert_eq!(packet.get(STRING, 0).unwrap(), "a");
        assert_eq!(packet.set(STRING, 1, "b".into()).unwrap_err().kind(), &ErrorKind::NoSuchValue { index: 1 });
        assert!(packet.is(&OTHER, 0) && !packet.is(&OTHER, 1));
    }

    #[test]
    fn rewinding_puts_values_before_those_that_were_not_read() {
        let mut packet = Wrapper::new(KEY);
        (1..=4).for_each(|it| packet.write(VAR_INT, it));
        packet.reset_reader();
        packet.passthrough(VAR_INT).unwrap();
        packet.passthrough(VAR_INT).unwrap();
        packet.rewind_reader(1);
        assert_eq!(packet.read(VAR_INT).unwrap(), 2);
        packet.passthrough_all().unwrap();
        assert_eq!(bytes(&packet), [1, 1, 3, 4]);
    }
}
