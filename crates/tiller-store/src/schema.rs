use redb::{
    Key, ReadTransaction, ReadableTable as _, TableDefinition, TableHandle as _, Value,
    WriteTransaction,
};

use crate::StoreError;

pub const SCHEMA: u32 = 1;

pub(crate) const ABOUT: TableDefinition<&str, u32> = TableDefinition::new("about");
pub(crate) const SCHEMA_KEY: &str = "schema";
pub(crate) const ITEMS: TableDefinition<(&str, &str), &[u8]> = TableDefinition::new("items");

pub(crate) fn replace_all_but_about(
    to: &WriteTransaction,
    from: &ReadTransaction,
) -> Result<Vec<String>, StoreError> {
    Ok(vec![replace(to, from, ITEMS)?])
}

fn replace<K: Key + 'static, V: Value + 'static>(
    to: &WriteTransaction,
    from: &ReadTransaction,
    table: TableDefinition<K, V>,
) -> Result<String, StoreError> {
    to.delete_table(table)?;

    let source = from.open_table(table)?;
    let mut target = to.open_table(table)?;

    for entry in source.iter()? {
        let (key, value) = entry?;

        target.insert(key.value(), value.value())?;
    }

    Ok(table.name().to_owned())
}
