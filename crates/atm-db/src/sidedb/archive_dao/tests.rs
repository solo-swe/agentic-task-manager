use atm_common::task_page::ListCount;
use atm_common::{ChangeCursor, Error, Task, TaskId};

use super::SidedbArchiveDao;
use crate::interface::Dao;
use crate::record_query::{Change, Query};

fn dao() -> SidedbArchiveDao {
    SidedbArchiveDao::new(ChangeCursor::of_text("now"))
}

fn task() -> Task {
    let mut task = Task::default();
    task.set_id(&TaskId::parse("T-1").unwrap());
    task
}

#[test]
fn it_holds_no_archived_task() {
    let dao = dao();
    assert_eq!(dao.read(&TaskId::parse("T-1").unwrap()).unwrap(), None);
    assert_eq!(dao.list(&Query::new(), None).unwrap().entries.len(), 0);
    assert_eq!(
        dao.count(&Query::new(), None).unwrap().total(),
        ListCount::new(0)
    );
}

#[test]
fn a_write_to_it_is_refused_and_a_delete_finds_nothing() {
    let mut dao = dao();
    assert!(matches!(dao.create(&task()), Err(Error::Failed { .. })));
    assert!(matches!(dao.update(&task()), Err(Error::Failed { .. })));
    assert!(matches!(
        dao.delete(&TaskId::parse("T-1").unwrap()),
        Err(Error::NotFound(_))
    ));
}

#[test]
fn its_changes_are_none_since_now_and_a_reset_since_another_time() {
    let dao = dao();
    assert_eq!(
        dao.changes(&ChangeCursor::of_text("now"))
            .unwrap()
            .changes
            .len(),
        0
    );
    assert!(matches!(
        dao.changes(&ChangeCursor::of_text("earlier"))
            .unwrap()
            .changes
            .as_slice(),
        [Change::Reset]
    ));
}
