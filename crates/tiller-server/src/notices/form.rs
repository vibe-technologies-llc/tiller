use uuid::Uuid;

use super::picture::Picture;

pub struct Form {
    boundary: String,
    bytes: Vec<u8>,
}

impl Form {
    pub fn new() -> Self {
        Self {
            boundary: format!("tillerd-{}", Uuid::new_v4().simple()),
            bytes: Vec::new(),
        }
    }

    pub fn text(mut self, name: &str, value: &str) -> Self {
        self.begin(&format!("form-data; name=\"{name}\""), None);
        self.bytes.extend_from_slice(value.as_bytes());
        self.bytes.extend_from_slice(b"\r\n");
        self
    }

    pub fn picture(mut self, name: &str, picture: &Picture) -> Self {
        self.begin(
            &format!(
                "form-data; name=\"{name}\"; filename=\"{}\"",
                picture.name()
            ),
            Some(picture.kind()),
        );
        self.bytes.extend_from_slice(picture.bytes());
        self.bytes.extend_from_slice(b"\r\n");
        self
    }

    pub fn whole(mut self) -> (String, Vec<u8>) {
        let end = format!("--{}--\r\n", self.boundary);

        self.bytes.extend_from_slice(end.as_bytes());

        (
            format!("multipart/form-data; boundary={}", self.boundary),
            self.bytes,
        )
    }

    fn begin(&mut self, disposition: &str, kind: Option<&str>) {
        let kind = kind.map_or_default(|kind| format!("Content-Type: {kind}\r\n"));
        let head = format!(
            "--{}\r\nContent-Disposition: {disposition}\r\n{kind}\r\n",
            self.boundary
        );

        self.bytes.extend_from_slice(head.as_bytes());
    }
}
