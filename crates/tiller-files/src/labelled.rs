use std::{fs::File, io::Read as _};

use tiller_gcode::{GcodeError, ObjectLabels};

use crate::{
    Destination, Files, FilesError,
    draft::Draft,
    handle::Handle,
    listing::{GCODE_ROOT, is_readable_gcode},
};

const PORTION: usize = 256 * 1024;

impl Files {
    pub(crate) fn labels_objects_of(&self, destination: &Destination) -> bool {
        self.labels_objects
            && destination.root == GCODE_ROOT
            && is_readable_gcode(&destination.name_on_arrival())
    }

    pub(crate) fn label_objects(
        &self,
        gcode: &File,
        folder: &Handle,
        name: &str,
    ) -> Result<Option<Draft>, FilesError> {
        let failed = |GcodeError::Read(error)| FilesError::at(name)(error);

        let Some(labels) = ObjectLabels::missing_from(gcode).map_err(failed)? else {
            return Ok(None);
        };

        let mut gcode = labels.added_to(gcode).map_err(failed)?;
        let mut labelled = self.draft(folder, name)?;
        let mut portion = vec![0; PORTION];

        loop {
            let read = gcode.read(&mut portion).map_err(FilesError::at(name))?;

            if read == 0 {
                return Ok(Some(labelled));
            }

            self.add_to(&mut labelled, &portion[..read], name)?;
        }
    }
}
