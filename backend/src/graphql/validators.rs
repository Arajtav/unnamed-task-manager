use async_graphql::{InputValueError, validators::CustomValidator};

fn check_name(field: &str, value: &str, max: usize) -> Result<(), InputValueError<String>> {
    let error = if value.is_empty() {
        "must not be empty"
    } else if value.trim() != value {
        "must not begin or end with whitespace"
    } else if value.chars().any(char::is_control) {
        "must not contain control characters"
    } else if value.len() > max {
        "is too long"
    } else {
        return Ok(());
    };

    Err(InputValueError::custom(format!("{field} {error}")))
}

macro_rules! name_validator {
    ($type:ident, $field:literal, $max:literal) => {
        pub struct $type;
        impl CustomValidator<String> for $type {
            fn check(&self, value: &String) -> Result<(), InputValueError<String>> {
                check_name($field, value, $max)
            }
        }
    };
}

name_validator!(Label, "Label", 64);
name_validator!(Title, "Title", 200);
name_validator!(BoardName, "Board name", 64);
name_validator!(Status, "Status name", 32);

pub struct Priority;
impl CustomValidator<i32> for Priority {
    fn check(&self, value: &i32) -> Result<(), InputValueError<i32>> {
        if !(-3..=3).contains(value) {
            return Err(InputValueError::custom("Priority must be between -3 and 3"));
        }

        Ok(())
    }
}

pub struct Handle;
impl CustomValidator<String> for Handle {
    fn check(&self, value: &String) -> Result<(), InputValueError<String>> {
        if !(3..=19).contains(&value.len()) {
            return Err(InputValueError::custom(
                "Handle must be between 3 and 19 characters",
            ));
        }

        if !value.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return Err(InputValueError::custom(
                "Handle can only contain letters, numbers, and hyphens",
            ));
        }

        if value.chars().any(|c| c.is_ascii_uppercase()) {
            return Err(InputValueError::custom("Handle must be lowercase"));
        }

        if !value.chars().next().unwrap().is_ascii_alphabetic() {
            return Err(InputValueError::custom("Handle must start with a letter"));
        }

        Ok(())
    }
}

pub struct Color;
impl CustomValidator<String> for Color {
    fn check(&self, value: &String) -> Result<(), InputValueError<String>> {
        if value.len() != 7
            || !value.starts_with('#')
            || !value[1..].chars().all(|c| c.is_ascii_hexdigit())
        {
            return Err(InputValueError::custom(
                "Color must be a 6-digit hex code starting with #",
            ));
        }

        Ok(())
    }
}

pub struct FiniteF32;
impl CustomValidator<f32> for FiniteF32 {
    fn check(&self, value: &f32) -> Result<(), InputValueError<f32>> {
        if !value.is_finite() {
            return Err(InputValueError::custom("Value must be a finite number"));
        }

        Ok(())
    }
}

pub struct Description;
impl CustomValidator<String> for Description {
    fn check(&self, value: &String) -> Result<(), InputValueError<String>> {
        if value.len() > 100_000 {
            return Err(InputValueError::custom("Description is too long"));
        }

        Ok(())
    }
}

pub struct ShortDescription;
impl CustomValidator<String> for ShortDescription {
    fn check(&self, value: &String) -> Result<(), InputValueError<String>> {
        if value.len() > 15000 {
            return Err(InputValueError::custom("Description is too long"));
        }

        Ok(())
    }
}
