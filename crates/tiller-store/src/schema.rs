use redb::TableDefinition;

pub const SCHEMA: u32 = 1;

pub(crate) const ABOUT: TableDefinition<&str, u32> = TableDefinition::new("about");
pub(crate) const SCHEMA_KEY: &str = "schema";
pub(crate) const ITEMS: TableDefinition<(&str, &str), &[u8]> = TableDefinition::new("items");
