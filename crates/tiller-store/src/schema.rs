use redb::{
    Key, ReadTransaction, ReadableTable as _, TableDefinition, TableHandle as _, Value,
    WriteTransaction,
};

use crate::{
    StoreError,
    gcode_check::GcodeCheckRow,
    gcode_file::GcodeRow,
    job::{LastJobRow, find_the_newest_job_of_every_file},
    last_print::LastPrintRow,
    stopped_klipper::StoppedKlipperRow,
};

pub const SCHEMA: u32 = 14;
pub const PRINTER_IDENTITY: &str = "tiller_identity";

pub(crate) const PRINTER_SEED: TableDefinition<(), &[u8; 32]> =
    TableDefinition::new(PRINTER_IDENTITY);

pub(crate) const ABOUT: TableDefinition<&str, u32> = TableDefinition::new("about");
pub(crate) const SCHEMA_KEY: &str = "schema";
pub(crate) const ITEMS: TableDefinition<(&str, &str), &[u8]> = TableDefinition::new("items");
pub(crate) const USERS: TableDefinition<&str, &[u8]> = TableDefinition::new("users");
pub(crate) const ACCESS: TableDefinition<&str, &str> = TableDefinition::new("access");
pub(crate) const GCODE_FILES: TableDefinition<&str, GcodeRow> = TableDefinition::new("gcode_files");
pub(crate) const LAST_PRINT: TableDefinition<(), LastPrintRow> = TableDefinition::new("last_print");
pub(crate) const JOBS: TableDefinition<u64, &[u8]> = TableDefinition::new("jobs");
pub(crate) const JOB_DETAILS: TableDefinition<u64, &[u8]> = TableDefinition::new("job_details");
pub(crate) const JOB_TOTALS: TableDefinition<(), &[u8]> = TableDefinition::new("job_totals");
pub(crate) const LAST_JOB: TableDefinition<(), LastJobRow> = TableDefinition::new("last_job");
pub(crate) const NEWEST_JOB_OF_FILE: TableDefinition<&str, u64> =
    TableDefinition::new("newest_job_of_file");
pub(crate) const JOB_QUEUE: TableDefinition<(), &[u8]> = TableDefinition::new("job_queue");
pub(crate) const STOPPED_KLIPPER: TableDefinition<(), StoppedKlipperRow> =
    TableDefinition::new("stopped_klipper");
pub(crate) const GCODE_CHECKS: TableDefinition<u128, GcodeCheckRow> =
    TableDefinition::new("gcode_checks");
pub(crate) const SPOOL_USE: TableDefinition<(), &[u8]> = TableDefinition::new("spool_use");
pub(crate) const IMPORTED_ITEMS: TableDefinition<(&str, &str), &[u8]> =
    TableDefinition::new("imported_items");
pub(crate) const IMPORTED_JOBS: TableDefinition<(&str, u64), ()> =
    TableDefinition::new("imported_jobs");
pub(crate) const IMPORTED_TOTALS: TableDefinition<(), &[u8]> =
    TableDefinition::new("imported_totals");
pub(crate) const KNOWN_UPDATES: TableDefinition<&str, &[u8]> =
    TableDefinition::new("known_updates");
pub(crate) const UNFINISHED_UPDATES: TableDefinition<&str, &[u8]> =
    TableDefinition::new("unfinished_updates");

pub(crate) const LIGHTS: TableDefinition<(), &[u8]> = TableDefinition::new("lights");

type Step = fn(&WriteTransaction) -> Result<(), StoreError>;

const STEPS: [Step; SCHEMA as usize] = [
    make_items,
    make_accounts,
    make_gcode_files,
    make_last_print,
    make_jobs,
    make_job_queue,
    make_stopped_klipper,
    make_gcode_checks,
    make_spool_use,
    make_imported,
    make_updates,
    find_the_newest_job_of_every_file,
    make_printer_identity,
    make_lights,
];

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

fn make_jobs(write: &WriteTransaction) -> Result<(), StoreError> {
    write.open_table(JOBS)?;
    write.open_table(JOB_DETAILS)?;
    write.open_table(JOB_TOTALS)?;
    write.open_table(LAST_JOB)?;

    Ok(())
}

fn make_job_queue(write: &WriteTransaction) -> Result<(), StoreError> {
    write.open_table(JOB_QUEUE)?;

    Ok(())
}

fn make_stopped_klipper(write: &WriteTransaction) -> Result<(), StoreError> {
    write.open_table(STOPPED_KLIPPER)?;

    Ok(())
}

fn make_gcode_checks(write: &WriteTransaction) -> Result<(), StoreError> {
    write.open_table(GCODE_CHECKS)?;

    Ok(())
}

fn make_spool_use(write: &WriteTransaction) -> Result<(), StoreError> {
    write.open_table(SPOOL_USE)?;

    Ok(())
}

fn make_imported(write: &WriteTransaction) -> Result<(), StoreError> {
    write.open_table(IMPORTED_ITEMS)?;
    write.open_table(IMPORTED_JOBS)?;
    write.open_table(IMPORTED_TOTALS)?;

    Ok(())
}

fn make_printer_identity(write: &WriteTransaction) -> Result<(), StoreError> {
    write.open_table(PRINTER_SEED)?;

    Ok(())
}

fn make_lights(write: &WriteTransaction) -> Result<(), StoreError> {
    write.open_table(LIGHTS)?;

    Ok(())
}

fn make_updates(write: &WriteTransaction) -> Result<(), StoreError> {
    write.open_table(KNOWN_UPDATES)?;
    write.open_table(UNFINISHED_UPDATES)?;

    Ok(())
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Knows {
    pub accounts: bool,
    pub jobs: bool,
}

impl Knows {
    pub const EVERYTHING: Self = Self {
        accounts: true,
        jobs: true,
    };
}

pub(crate) fn replace_all_but_about(
    to: &WriteTransaction,
    from: &ReadTransaction,
    source: Knows,
) -> Result<Vec<String>, StoreError> {
    empty(to, LAST_PRINT)?;

    let mut tables = vec![
        replace(to, from, ITEMS)?,
        replace(to, from, GCODE_FILES)?,
        replace(to, from, GCODE_CHECKS)?,
        replace(to, from, IMPORTED_ITEMS)?,
        replace(to, from, LIGHTS)?,
    ];

    if source.jobs {
        tables.extend([
            replace(to, from, JOBS)?,
            replace(to, from, JOB_DETAILS)?,
            replace(to, from, JOB_TOTALS)?,
            replace(to, from, LAST_JOB)?,
            replace(to, from, NEWEST_JOB_OF_FILE)?,
            replace(to, from, IMPORTED_JOBS)?,
            replace(to, from, IMPORTED_TOTALS)?,
        ]);
    }

    if source.accounts {
        tables.extend([replace(to, from, USERS)?, replace(to, from, ACCESS)?]);
    }

    Ok(tables)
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
