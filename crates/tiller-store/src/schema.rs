use redb::{
    Key, ReadTransaction, ReadableTable as _, TableDefinition, TableHandle as _, Value,
    WriteTransaction,
};

use crate::{StoreError, gcode_file::GcodeRow, last_print::LastPrintRow};

pub const SCHEMA: u32 = 4;

pub(crate) const ABOUT: TableDefinition<&str, u32> = TableDefinition::new("about");
pub(crate) const SCHEMA_KEY: &str = "schema";
pub(crate) const ITEMS: TableDefinition<(&str, &str), &[u8]> = TableDefinition::new("items");
pub(crate) const USERS: TableDefinition<&str, &[u8]> = TableDefinition::new("users");
pub(crate) const ACCESS: TableDefinition<&str, &str> = TableDefinition::new("access");
pub(crate) const GCODE_FILES: TableDefinition<&str, GcodeRow> = TableDefinition::new("gcode_files");
pub(crate) const LAST_PRINT: TableDefinition<(), LastPrintRow> = TableDefinition::new("last_print");

type Step = fn(&WriteTransaction) -> Result<(), StoreError>;

const STEPS: [Step; SCHEMA as usize] =
    [make_items, make_accounts, make_gcode_files, make_last_print];

pub(crate) fn upgrade(write: &WriteTransaction, found: u32) -> Result<(), StoreError> {
    STEPS
        .iter()
        .skip(found as usize)
        .try_for_each(|step| step(write))
}

fn make_items(write: &WriteTransaction) -> Result<(), StoreError> {
    write.open_table(ITEMS)?;

    Ok(())
}

fn make_accounts(write: &WriteTransaction) -> Result<(), StoreError> {
    write.open_table(USERS)?;
    write.open_table(ACCESS)?;

    Ok(())
}

fn make_gcode_files(write: &WriteTransaction) -> Result<(), StoreError> {
    write.open_table(GCODE_FILES)?;

    Ok(())
}

fn make_last_print(write: &WriteTransaction) -> Result<(), StoreError> {
    write.open_table(LAST_PRINT)?;

    Ok(())
}

pub(crate) fn replace_all_but_about(
    to: &WriteTransaction,
    from: &ReadTransaction,
) -> Result<Vec<String>, StoreError> {
    let mut tables = replace_all_but_accounts(to, from)?;

    tables.extend([replace(to, from, USERS)?, replace(to, from, ACCESS)?]);

    Ok(tables)
}

pub(crate) fn replace_all_but_accounts(
    to: &WriteTransaction,
    from: &ReadTransaction,
) -> Result<Vec<String>, StoreError> {
    empty(to, LAST_PRINT)?;

    Ok(vec![
        replace(to, from, ITEMS)?,
        replace(to, from, GCODE_FILES)?,
    ])
}

fn empty<K: Key + 'static, V: Value + 'static>(
    to: &WriteTransaction,
    table: TableDefinition<K, V>,
) -> Result<(), StoreError> {
    to.delete_table(table)?;
    to.open_table(table)?;

    Ok(())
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
