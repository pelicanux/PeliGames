//! The voice rooms that end when everybody leaves, for the interface.
use crate::{DesktopServices, proton::runtime};
use peligames_core::matrix::temporary as rooms;

impl DesktopServices {
    pub fn matrix_open_temporary_room(
        &self,
        name: &str,
        places: &[String],
    ) -> Result<(String, Vec<rooms::Notice>), String> {
        runtime()?.block_on(rooms::open_temporary_room(name, places))
    }

    pub fn matrix_find_temporary_rooms(
        &self,
        places: &[String],
    ) -> (rooms::TemporaryNews, Vec<String>) {
        match runtime() {
            Ok(runtime) => runtime.block_on(rooms::find_temporary_rooms(places)),
            Err(_) => (Default::default(), places.to_vec()),
        }
    }

    pub fn matrix_inspect_temporary_room(
        &self,
        room: &str,
    ) -> Result<Option<rooms::Found>, String> {
        runtime()?.block_on(rooms::inspect_temporary_room(room))
    }

    pub fn matrix_close_temporary_room(&self, notices: &[rooms::Notice]) -> Result<(), String> {
        runtime()?.block_on(rooms::close_temporary_room(notices))
    }

    pub fn matrix_leave_temporary_room(&self, room: &str) -> Result<(), String> {
        runtime()?.block_on(rooms::leave_temporary_room(room))
    }
}
