//! `Validate` for references, smart pointers, `Option`, sequences and maps.

mod maps;
mod option;
mod pointers;
mod sequences;
pub(crate) mod walk;

#[cfg(test)]
mod tests;
