//! A command's request, as the page sends it (ATM-1195): its TypeScript type is the request's own, and a body that
//! doesn't fit is the command's refusal (`Invalid`), never Tauri's argument error, which would only tell the user that
//! the app is broken.

use std::fmt;
use std::marker::PhantomData;

use serde::de::value::MapAccessDeserializer;
use serde::de::{self, Deserialize, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};

use super::state::AppError;

/// The request `T`, or why the body isn't one. Only an object is a request: a list would fill its fields in order.
#[derive(Debug)]
pub struct RequestBody<T>(Result<T, String>);

impl<T> RequestBody<T> {
    /// The request.
    ///
    /// # Errors
    /// `Invalid`, naming what doesn't fit (not an object, an unknown field, a missing one, a wrong type).
    pub(super) fn request(self) -> Result<T, AppError> {
        self.0
            .map_err(|why| atm_common::Error::Invalid(format!("not this request: {why}")).into())
    }
}

#[cfg(test)]
impl<T: serde::de::DeserializeOwned> RequestBody<T> {
    /// `body` as the page would send it, read as a command's argument is.
    pub(super) fn from_json(body: serde_json::Value) -> Self {
        serde_json::from_value(body).expect("a body is always read")
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for RequestBody<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(BodyVisitor(PhantomData))
    }
}

impl<T: specta::Type> specta::Type for RequestBody<T> {
    fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
        T::definition(types)
    }
}

/// Reads an object as `T`, keeping its refusal, and anything else as no request.
struct BodyVisitor<T>(PhantomData<T>);

/// A body that isn't an object, which no request is.
fn not_an_object<T>() -> RequestBody<T> {
    RequestBody(Err("the body is an object".into()))
}

impl<'de, T: Deserialize<'de>> Visitor<'de> for BodyVisitor<T> {
    type Value = RequestBody<T>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a request, an object")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        match T::deserialize(MapAccessDeserializer::new(&mut map)) {
            Ok(request) => Ok(RequestBody(Ok(request))),
            Err(why) => {
                // What the request didn't read is read past, so the arguments read on
                while let Ok(Some(_)) = map.next_entry::<IgnoredAny, IgnoredAny>() {}
                Ok(RequestBody(Err(why.to_string())))
            }
        }
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        while let Ok(Some(_)) = seq.next_element::<IgnoredAny>() {}
        Ok(not_an_object())
    }

    fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
        Ok(not_an_object())
    }

    fn visit_bool<E: de::Error>(self, _: bool) -> Result<Self::Value, E> {
        Ok(not_an_object())
    }

    fn visit_i64<E: de::Error>(self, _: i64) -> Result<Self::Value, E> {
        Ok(not_an_object())
    }

    fn visit_u64<E: de::Error>(self, _: u64) -> Result<Self::Value, E> {
        Ok(not_an_object())
    }

    fn visit_f64<E: de::Error>(self, _: f64) -> Result<Self::Value, E> {
        Ok(not_an_object())
    }

    fn visit_str<E: de::Error>(self, _: &str) -> Result<Self::Value, E> {
        Ok(not_an_object())
    }
}

#[cfg(test)]
mod tests;
