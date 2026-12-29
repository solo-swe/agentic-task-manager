use atm_common::task_page::ListCount;
use atm_common::{ChangeCursor, Error, Result};

use super::StoreVariant;
use crate::interface::Dao;
use crate::record_query::{Change, ChangeBatch, Field, FieldCounts, FieldValue, Page, Query};

#[derive(Debug, Clone, PartialEq)]
struct ArmDao(&'static str);

impl Dao<String> for ArmDao {
    type Id = u8;
    type Position = u8;

    fn create(&mut self, record: &String) -> Result<String> {
        Ok(format!("{} created {record}", self.0))
    }

    fn read(&self, id: &u8) -> Result<Option<String>> {
        Ok(Some(format!("{} read {id}", self.0)))
    }

    fn update(&mut self, record: &String) -> Result<String> {
        Ok(format!("{} updated {record}", self.0))
    }

    fn delete(&mut self, id: &u8) -> Result<()> {
        Err(Error::NotFound(format!("{} has no {id}", self.0)))
    }

    fn list(&self, _query: &Query, after: Option<&u8>) -> Result<Page<String, u8>> {
        let at = after.copied().unwrap_or(0);
        Ok(Page {
            entries: vec![format!("{} from {at}", self.0)],
            next: Some(at + 1),
        })
    }

    fn count(&self, _query: &Query, by: Option<Field>) -> Result<FieldCounts> {
        let total = ListCount::of_len(self.0.len());
        Ok(match by {
            Some(field) => {
                FieldCounts::of_values(total, vec![(FieldValue::Text(field.name().into()), total)])
            }
            None => FieldCounts::of_total(total),
        })
    }

    fn changes(&self, since: &ChangeCursor) -> Result<ChangeBatch<String, u8>> {
        Ok(ChangeBatch {
            changes: vec![Change::Kept(format!("{} after {}", self.0, since.as_str()))],
            cursor: ChangeCursor::of_text(self.0),
        })
    }
}

type Variant = StoreVariant<ArmDao, ArmDao, ArmDao>;

fn arms() -> [Variant; 2] {
    [
        StoreVariant::JsonGit(ArmDao("jsongit")),
        StoreVariant::Memory(ArmDao("memory")),
    ]
}

#[test]
fn each_call_is_passed_to_its_arm() {
    for (mut dao, name) in arms().into_iter().zip(["jsongit", "memory"]) {
        assert_eq!(
            dao.create(&"x".into()).unwrap(),
            format!("{name} created x")
        );
        assert_eq!(dao.read(&4).unwrap(), Some(format!("{name} read 4")));
        assert_eq!(
            dao.update(&"y".into()).unwrap(),
            format!("{name} updated y")
        );
        assert_eq!(
            dao.delete(&4).unwrap_err(),
            Error::NotFound(format!("{name} has no 4"))
        );
        let named = FieldValue::Text("sprint".into());
        let counted = dao
            .count(&Query::new(), Some(Field::named("sprint")))
            .unwrap();
        assert_eq!(
            (counted.total(), counted.of(&named)),
            (ListCount::of_len(name.len()), ListCount::of_len(name.len()))
        );
        assert_eq!(
            dao.changes(&ChangeCursor::of_text("c1")).unwrap(),
            ChangeBatch {
                changes: vec![Change::Kept(format!("{name} after c1"))],
                cursor: ChangeCursor::of_text(name),
            }
        );
    }
}

#[test]
fn the_files_store_keeps_its_task_files_in_the_working_tree_and_memory_none() {
    let dir = atm_common::test_dir::TestDir::new();
    std::fs::create_dir(dir.path().join(atm_common::TASK_DIR)).unwrap();
    let paths =
        crate::jsongit::paths::paths_at(dir.path(), &crate::test_support::outside_git()).unwrap();
    let files = super::TaskStore::JsonGit(Box::new(crate::JsonGitStore::new(paths)));
    assert_eq!(
        files.data_files(),
        [
            ".agentic-task-manager/tasks.json",
            ".agentic-task-manager/tasks-archive.json",
            ".agentic-task-manager/inbox.json",
            ".agentic-task-manager/inbox-archive.json",
        ]
    );
    let memory = crate::SharedMemoryStore::new(crate::MemoryStore::without_data()).open();
    assert_eq!(memory.data_files(), Vec::<String>::new());
}

#[test]
fn a_list_goes_on_from_its_own_arms_position_and_refuses_another_arms() {
    let wrap = [StoreVariant::JsonGit(1), StoreVariant::Memory(1)];
    for (dao, own) in arms().iter().zip(&wrap) {
        let first = dao.list(&Query::new(), None).unwrap();
        assert_eq!(
            first.next.as_ref(),
            Some(own),
            "the arm's position, wrapped"
        );
        let second = dao.list(&Query::new(), first.next.as_ref()).unwrap();
        assert!(
            second.entries[0].ends_with("from 1"),
            "{:?}",
            second.entries
        );
        for other in wrap.iter().filter(|other| *other != own) {
            assert!(matches!(
                dao.list(&Query::new(), Some(other)),
                Err(Error::Invalid(_))
            ));
        }
    }
}
