use crate::cops::support::project_index_help::only_with_index;
use crate::plugin::CopDef;

pub(crate) fn def() -> CopDef {
    only_with_index("Lint/SuperArgumentMismatch")
}
