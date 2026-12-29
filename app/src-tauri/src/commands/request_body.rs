use std::fmt;
use std::marker::PhantomData;

use serde::de::value::MapAccessDeserializer;
use serde::de::{self, Deserialize, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};

use super::state::AppError;

/// The request `T`, or why the body isn't one. Only an object is a request: a list would fill its fields in order.
#[derive(Debug)]
pub struct RequestBody<T>(Result<T, String>);

impl<T> RequestBody<T> {
    pub(super) fn request(self) -> Result<T, AppError> {
        self.0
            .map_err(|why| atm_common::Error::Invalid(format!("not this request: {why}")).into())
    }
}

#[cfg(test)]
impl<T: serde::de::DeserializeOwned> RequestBody<T> {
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

struct BodyVisitor<T>(PhantomData<T>);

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
