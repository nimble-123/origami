//! ABAP-FIX-031: `IF … RETURN` instead of a long `IF` block at the end of
//! a procedure.

use super::abap_fix_030::block_at_end;
use crate::{Edit, Transition, Violation};

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    block_at_end(
        t,
        edit,
        &["METHOD", "FORM", "FUNCTION"],
        "procedure",
        "RETURN",
    )
}
