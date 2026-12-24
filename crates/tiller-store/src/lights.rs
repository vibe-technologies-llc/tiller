use redb::{ReadableDatabase as _, ReadableTable as _};
use serde_json::Value;

use crate::{Store, StoreError, schema::LIGHTS};

impl Store {
    pub fn lights(&self) -> Result<Option<Value>, StoreError> {
        let table = self.database.begin_read()?.open_table(LIGHTS)?;
        let kept = table.get(())?;

        Ok(kept
            .map(|kept| serde_json::from_slice(kept.value()))
            .transpose()?)
    }

    pub fn keep_lights(&self, lights: &Value) -> Result<(), StoreError> {
        let row = serde_json::to_vec(lights)?;
        let write = self.database.begin_write()?;

        write.open_table(LIGHTS)?.insert((), row.as_slice())?;
        write.commit()?;

        Ok(())
    }
}
