//! Typed values and sidedb's (ATM-1187): a record's fields are serialized straight to sidedb's [`Scalar`]s and read
//! back from them, with nothing between. The data model is JSON's, as atm's records have it: a number keeps its kind
//! (an integer stays one), a list and an object are kept whole, a float that isn't finite reads as nothing, and an
//! enum's variant is its name (with its value, an object of one field).

use std::collections::BTreeMap;
use std::fmt::Display;

use serde::de::value::{MapDeserializer, SeqDeserializer};
use serde::de::{self, DeserializeOwned, IntoDeserializer, Unexpected, Visitor};
use serde::ser::{self, Serialize};
use sidedb::Scalar;

/// Why a value couldn't be made a scalar, or read from one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScalarError(String);

impl Display for ScalarError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ScalarError {}

impl ser::Error for ScalarError {
    fn custom<T: Display>(message: T) -> Self {
        Self(message.to_string())
    }
}

impl de::Error for ScalarError {
    fn custom<T: Display>(message: T) -> Self {
        Self(message.to_string())
    }
}

/// `value` as sidedb keeps it.
///
/// # Errors
/// When `value`'s serialization fails, or gives a map whose key isn't a text or a number.
pub fn to_scalar<T: Serialize + ?Sized>(value: &T) -> Result<Scalar, ScalarError> {
    value.serialize(ScalarSerializer)
}

/// `T` read from what sidedb keeps.
///
/// # Errors
/// When `T` can't be read from it.
pub fn from_scalar<T: DeserializeOwned>(scalar: &Scalar) -> Result<T, ScalarError> {
    T::deserialize(ScalarDeserializer(scalar))
}

/// `T` read from an object whose fields are `fields`, in their order: an item's fields, which `T` keeps the order of.
///
/// # Errors
/// When `T` can't be read from them.
pub fn from_fields<'a, T: DeserializeOwned>(
    fields: impl IntoIterator<Item = (&'a str, &'a Scalar)>,
) -> Result<T, ScalarError> {
    T::deserialize(MapDeserializer::new(
        fields
            .into_iter()
            .map(|(name, value)| (name, ScalarDeserializer(value))),
    ))
}

/// A field's value as read from an item, as a scalar: text as a string, a list as a list, a counter as a float.
#[must_use]
pub fn field_scalar(value: &sidedb::Value) -> Scalar {
    match value {
        sidedb::Value::Scalar(scalar) => scalar.clone(),
        sidedb::Value::Text(text) => Scalar::String(text.clone()),
        sidedb::Value::List(items) => Scalar::List(items.clone()),
        sidedb::Value::Counter(n) => Scalar::Float(*n),
    }
}

/// Serializes a value into a [`Scalar`].
struct ScalarSerializer;

/// A list being serialized.
struct ListBuilder(Vec<Scalar>);

/// A map (or a struct) being serialized, and the key of the value that comes next.
#[derive(Default)]
struct MapBuilder {
    map: BTreeMap<String, Scalar>,
    key: Option<String>,
}

/// An enum's variant with a value being serialized: its name, and the list or the object it holds.
struct VariantBuilder<T> {
    name: &'static str,
    value: T,
}

/// An enum's variant with its value, as JSON has it: an object of one field.
fn variant(name: &str, value: Scalar) -> Scalar {
    Scalar::Map(BTreeMap::from([(name.to_owned(), value)]))
}

/// A map's key: a text as it is, a number or a boolean as its text.
fn key_of(key: Scalar) -> Result<String, ScalarError> {
    match key {
        Scalar::String(text) => Ok(text),
        Scalar::Int(n) => Ok(n.to_string()),
        Scalar::Bool(b) => Ok(b.to_string()),
        _ => Err(ser::Error::custom("a map's key must be a text or a number")),
    }
}

impl ser::Serializer for ScalarSerializer {
    type Ok = Scalar;
    type Error = ScalarError;
    type SerializeSeq = ListBuilder;
    type SerializeTuple = ListBuilder;
    type SerializeTupleStruct = ListBuilder;
    type SerializeTupleVariant = VariantBuilder<Vec<Scalar>>;
    type SerializeMap = MapBuilder;
    type SerializeStruct = MapBuilder;
    type SerializeStructVariant = VariantBuilder<BTreeMap<String, Scalar>>;

    fn serialize_bool(self, v: bool) -> Result<Scalar, ScalarError> {
        Ok(Scalar::Bool(v))
    }

    fn serialize_i8(self, v: i8) -> Result<Scalar, ScalarError> {
        Ok(Scalar::Int(v.into()))
    }

    fn serialize_i16(self, v: i16) -> Result<Scalar, ScalarError> {
        Ok(Scalar::Int(v.into()))
    }

    fn serialize_i32(self, v: i32) -> Result<Scalar, ScalarError> {
        Ok(Scalar::Int(v.into()))
    }

    fn serialize_i64(self, v: i64) -> Result<Scalar, ScalarError> {
        Ok(Scalar::Int(v))
    }

    fn serialize_u8(self, v: u8) -> Result<Scalar, ScalarError> {
        Ok(Scalar::Int(v.into()))
    }

    fn serialize_u16(self, v: u16) -> Result<Scalar, ScalarError> {
        Ok(Scalar::Int(v.into()))
    }

    fn serialize_u32(self, v: u32) -> Result<Scalar, ScalarError> {
        Ok(Scalar::Int(v.into()))
    }

    #[allow(
        clippy::cast_precision_loss,
        reason = "past i64, a number is a float, as JSON's readers take it"
    )]
    fn serialize_u64(self, v: u64) -> Result<Scalar, ScalarError> {
        Ok(i64::try_from(v).map_or(Scalar::Float(v as f64), Scalar::Int))
    }

    fn serialize_f32(self, v: f32) -> Result<Scalar, ScalarError> {
        Ok(Scalar::Float(v.into()))
    }

    fn serialize_f64(self, v: f64) -> Result<Scalar, ScalarError> {
        Ok(Scalar::Float(v))
    }

    fn serialize_char(self, v: char) -> Result<Scalar, ScalarError> {
        Ok(Scalar::String(v.to_string()))
    }

    fn serialize_str(self, v: &str) -> Result<Scalar, ScalarError> {
        Ok(Scalar::String(v.to_owned()))
    }

    fn serialize_bytes(self, v: &[u8]) -> Result<Scalar, ScalarError> {
        Ok(Scalar::List(
            v.iter().map(|b| Scalar::Int((*b).into())).collect(),
        ))
    }

    fn serialize_none(self) -> Result<Scalar, ScalarError> {
        Ok(Scalar::Null)
    }

    fn serialize_some<T: Serialize + ?Sized>(self, value: &T) -> Result<Scalar, ScalarError> {
        value.serialize(self)
    }

    fn serialize_unit(self) -> Result<Scalar, ScalarError> {
        Ok(Scalar::Null)
    }

    fn serialize_unit_struct(self, _: &'static str) -> Result<Scalar, ScalarError> {
        Ok(Scalar::Null)
    }

    fn serialize_unit_variant(
        self,
        _: &'static str,
        _: u32,
        name: &'static str,
    ) -> Result<Scalar, ScalarError> {
        Ok(Scalar::String(name.to_owned()))
    }

    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        value: &T,
    ) -> Result<Scalar, ScalarError> {
        value.serialize(self)
    }

    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        _: u32,
        name: &'static str,
        value: &T,
    ) -> Result<Scalar, ScalarError> {
        Ok(variant(name, value.serialize(self)?))
    }

    fn serialize_seq(self, len: Option<usize>) -> Result<ListBuilder, ScalarError> {
        Ok(ListBuilder(Vec::with_capacity(len.unwrap_or(0))))
    }

    fn serialize_tuple(self, len: usize) -> Result<ListBuilder, ScalarError> {
        self.serialize_seq(Some(len))
    }

    fn serialize_tuple_struct(
        self,
        _: &'static str,
        len: usize,
    ) -> Result<ListBuilder, ScalarError> {
        self.serialize_seq(Some(len))
    }

    fn serialize_tuple_variant(
        self,
        _: &'static str,
        _: u32,
        name: &'static str,
        len: usize,
    ) -> Result<VariantBuilder<Vec<Scalar>>, ScalarError> {
        Ok(VariantBuilder {
            name,
            value: Vec::with_capacity(len),
        })
    }

    fn serialize_map(self, _: Option<usize>) -> Result<MapBuilder, ScalarError> {
        Ok(MapBuilder::default())
    }

    fn serialize_struct(self, _: &'static str, _: usize) -> Result<MapBuilder, ScalarError> {
        Ok(MapBuilder::default())
    }

    fn serialize_struct_variant(
        self,
        _: &'static str,
        _: u32,
        name: &'static str,
        _: usize,
    ) -> Result<VariantBuilder<BTreeMap<String, Scalar>>, ScalarError> {
        Ok(VariantBuilder {
            name,
            value: BTreeMap::new(),
        })
    }
}

impl ser::SerializeSeq for ListBuilder {
    type Ok = Scalar;
    type Error = ScalarError;

    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), ScalarError> {
        self.0.push(to_scalar(value)?);
        Ok(())
    }

    fn end(self) -> Result<Scalar, ScalarError> {
        Ok(Scalar::List(self.0))
    }
}

impl ser::SerializeTuple for ListBuilder {
    type Ok = Scalar;
    type Error = ScalarError;

    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), ScalarError> {
        ser::SerializeSeq::serialize_element(self, value)
    }

    fn end(self) -> Result<Scalar, ScalarError> {
        ser::SerializeSeq::end(self)
    }
}

impl ser::SerializeTupleStruct for ListBuilder {
    type Ok = Scalar;
    type Error = ScalarError;

    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), ScalarError> {
        ser::SerializeSeq::serialize_element(self, value)
    }

    fn end(self) -> Result<Scalar, ScalarError> {
        ser::SerializeSeq::end(self)
    }
}

impl ser::SerializeTupleVariant for VariantBuilder<Vec<Scalar>> {
    type Ok = Scalar;
    type Error = ScalarError;

    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), ScalarError> {
        self.value.push(to_scalar(value)?);
        Ok(())
    }

    fn end(self) -> Result<Scalar, ScalarError> {
        Ok(variant(self.name, Scalar::List(self.value)))
    }
}

impl ser::SerializeMap for MapBuilder {
    type Ok = Scalar;
    type Error = ScalarError;

    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result<(), ScalarError> {
        self.key = Some(key_of(to_scalar(key)?)?);
        Ok(())
    }

    fn serialize_value<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), ScalarError> {
        let key = self
            .key
            .take()
            .ok_or_else(|| <ScalarError as ser::Error>::custom("a map's value before its key"))?;
        self.map.insert(key, to_scalar(value)?);
        Ok(())
    }

    fn end(self) -> Result<Scalar, ScalarError> {
        Ok(Scalar::Map(self.map))
    }
}

impl ser::SerializeStruct for MapBuilder {
    type Ok = Scalar;
    type Error = ScalarError;

    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), ScalarError> {
        self.map.insert(key.to_owned(), to_scalar(value)?);
        Ok(())
    }

    fn end(self) -> Result<Scalar, ScalarError> {
        Ok(Scalar::Map(self.map))
    }
}

impl ser::SerializeStructVariant for VariantBuilder<BTreeMap<String, Scalar>> {
    type Ok = Scalar;
    type Error = ScalarError;

    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), ScalarError> {
        self.value.insert(key.to_owned(), to_scalar(value)?);
        Ok(())
    }

    fn end(self) -> Result<Scalar, ScalarError> {
        Ok(variant(self.name, Scalar::Map(self.value)))
    }
}

/// Reads a value from a [`Scalar`].
#[derive(Clone, Copy)]
struct ScalarDeserializer<'a>(&'a Scalar);

/// What a scalar is, as serde's messages name a value of the wrong type.
fn unexpected(scalar: &Scalar) -> Unexpected<'_> {
    match scalar {
        Scalar::Null => Unexpected::Unit,
        Scalar::Bool(b) => Unexpected::Bool(*b),
        Scalar::Int(n) => Unexpected::Signed(*n),
        Scalar::Float(f) => Unexpected::Float(*f),
        Scalar::String(text) => Unexpected::Str(text),
        Scalar::List(_) => Unexpected::Seq,
        Scalar::Map(_) => Unexpected::Map,
    }
}

impl IntoDeserializer<'_, ScalarError> for ScalarDeserializer<'_> {
    type Deserializer = Self;

    fn into_deserializer(self) -> Self {
        self
    }
}

impl<'de> de::Deserializer<'de> for ScalarDeserializer<'_> {
    type Error = ScalarError;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, ScalarError> {
        match self.0 {
            Scalar::Null => visitor.visit_unit(),
            Scalar::Bool(b) => visitor.visit_bool(*b),
            Scalar::Int(n) => visitor.visit_i64(*n),
            Scalar::Float(f) => visitor.visit_f64(*f),
            Scalar::String(text) => visitor.visit_str(text),
            Scalar::List(items) => {
                let mut seq = SeqDeserializer::new(items.iter().map(ScalarDeserializer));
                let read = visitor.visit_seq(&mut seq)?;
                seq.end()?;
                Ok(read)
            }
            Scalar::Map(fields) => {
                let mut map = MapDeserializer::new(
                    fields
                        .iter()
                        .map(|(name, value)| (name.as_str(), ScalarDeserializer(value))),
                );
                let read = visitor.visit_map(&mut map)?;
                map.end()?;
                Ok(read)
            }
        }
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, ScalarError> {
        match self.0 {
            Scalar::Null => visitor.visit_none(),
            _ => visitor.visit_some(self),
        }
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        visitor: V,
    ) -> Result<V::Value, ScalarError> {
        visitor.visit_newtype_struct(self)
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _: &'static str,
        _: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, ScalarError> {
        let one_field = match self.0 {
            Scalar::String(name) => {
                return visitor.visit_enum(IntoDeserializer::<ScalarError>::into_deserializer(
                    name.as_str(),
                ));
            }
            Scalar::Map(fields) => {
                let mut each = fields.iter();
                match (each.next(), each.next()) {
                    (Some(field), None) => Some(field),
                    _ => None,
                }
            }
            _ => None,
        };
        match one_field {
            Some((name, value)) => visitor.visit_enum(VariantDeserializer { name, value }),
            None => Err(de::Error::invalid_type(unexpected(self.0), &"an enum")),
        }
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf unit unit_struct seq tuple
        tuple_struct map struct identifier ignored_any
    }
}

/// An enum's variant with its value: an object of one field, its name the variant's.
struct VariantDeserializer<'a> {
    name: &'a str,
    value: &'a Scalar,
}

impl<'de, 'a> de::EnumAccess<'de> for VariantDeserializer<'a> {
    type Error = ScalarError;
    type Variant = ScalarDeserializer<'a>;

    fn variant_seed<V: de::DeserializeSeed<'de>>(
        self,
        seed: V,
    ) -> Result<(V::Value, ScalarDeserializer<'a>), ScalarError> {
        let name = seed.deserialize(IntoDeserializer::<ScalarError>::into_deserializer(
            self.name,
        ))?;
        Ok((name, ScalarDeserializer(self.value)))
    }
}

impl<'de> de::VariantAccess<'de> for ScalarDeserializer<'_> {
    type Error = ScalarError;

    fn unit_variant(self) -> Result<(), ScalarError> {
        match self.0 {
            Scalar::Null => Ok(()),
            other => Err(de::Error::invalid_type(unexpected(other), &"no value")),
        }
    }

    fn newtype_variant_seed<T: de::DeserializeSeed<'de>>(
        self,
        seed: T,
    ) -> Result<T::Value, ScalarError> {
        seed.deserialize(self)
    }

    fn tuple_variant<V: Visitor<'de>>(self, _: usize, visitor: V) -> Result<V::Value, ScalarError> {
        de::Deserializer::deserialize_seq(self, visitor)
    }

    fn struct_variant<V: Visitor<'de>>(
        self,
        _: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, ScalarError> {
        de::Deserializer::deserialize_map(self, visitor)
    }
}

#[cfg(test)]
mod tests;
