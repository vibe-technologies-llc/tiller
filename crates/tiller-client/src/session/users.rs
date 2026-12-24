use std::sync::{OnceLock, Weak};

use serde_json::Value;
use tiller_protocol::{
    Call, ErrorCode, RpcError, Secret,
    calls::{
        access::{
            CreateUser, DeleteUser, GetApiKey, GetUser, ListUsers, RenewApiKey, ResetPassword,
        },
        printer::Acknowledged,
    },
};

use super::{
    Session,
    pending::{Pending, Step},
    reply_to,
};
use crate::{
    CallError, CallId, Notice, SessionError, Ticket, Topic, UserDeed, UserForm, UsersCard,
    reply::Reply,
    ticket::{Settle, issue},
    users::Work,
};

impl Session {
    pub(super) fn manage_users(
        &mut self,
        deed: UserDeed,
    ) -> Result<Ticket<Acknowledged>, SessionError> {
        let mut show = None;

        let (sent, method) = match deed.0 {
            Work::Read => (self.send(&GetUser {}), GetUser::METHOD),
            Work::Add { name, password } => (
                self.send(&CreateUser {
                    username: name,
                    password,
                }),
                CreateUser::METHOD,
            ),
            Work::Password { old, new } => (
                self.send(&ResetPassword {
                    password: old,
                    new_password: new,
                }),
                ResetPassword::METHOD,
            ),
            Work::Remove(username) => (self.send(&DeleteUser { username }), DeleteUser::METHOD),

            Work::Show(key) => {
                show = Some(key.while_open());
                (self.send(&GetApiKey {}), GetApiKey::METHOD)
            }

            Work::Renew => (self.send(&RenewApiKey {}), RenewApiKey::METHOD),
        };
        let id = sent.map_err(SessionError::Unwritable)?;

        let (ticket, caller) = issue(CallId(id), method);

        if method != GetUser::METHOD {
            self.accounts.changing = true;
            self.changes.note(Topic::Users);
        }

        self.pending.insert(id, Pending::User { caller, show });

        Ok(ticket)
    }

    pub(super) fn users_changed(&mut self) {
        self.accounts.list.were_changed();
        self.read_user_list();
    }

    fn read_user_list(&mut self) {
        if self.accounts.who.is_some() && UsersCard::available(self) && self.accounts.list.asks() {
            self.ask(&ListUsers {}, Step::Users);
        }
    }

    pub(super) fn took_users(&mut self, answer: Result<Value, RpcError>) {
        let answer = match reply_to::<ListUsers>(answer) {
            Reply::Told(list) => Ok(list),

            Reply::Failed(words) => {
                self.changes.told.push(Notice {
                    title: UsersCard::READ.to_owned(),
                    words: words.clone(),
                });
                Err(words)
            }

            Reply::NotServed => {
                self.accounts.unavailable = true;
                self.changes.note(Topic::Users);
                return;
            }
        };

        if self.accounts.list.took(answer) {
            self.changes.note(Topic::Users);
        }

        self.read_user_list();
    }

    pub(super) fn took_user_answer(
        &mut self,
        id: i64,
        caller: Box<dyn Settle>,
        show: Option<Weak<OnceLock<Secret>>>,
        answer: Result<Value, RpcError>,
    ) {
        let method = caller.method();

        if method != GetUser::METHOD {
            self.accounts.changing = false;
        }

        self.changes.note(Topic::Users);

        let result = match answer {
            Err(error) => {
                if error.code == ErrorCode::METHOD_NOT_FOUND {
                    self.accounts.unavailable = true;
                }
                Err(CallError::Refused(error))
            }

            Ok(value) if method == GetUser::METHOD => {
                if let Ok(who) = serde_json::from_value(value) {
                    self.accounts.who = Some(who);
                    self.users_changed();
                    Ok(())
                } else {
                    self.accounts.unavailable = true;
                    Err(CallError::Lost)
                }
            }

            Ok(value) if matches!(method, GetApiKey::METHOD | RenewApiKey::METHOD) => {
                if let Ok(key) = serde_json::from_value::<Secret>(value)
                    && !key.reveal().is_empty()
                {
                    if method == RenewApiKey::METHOD {
                        self.take_renewed_key(&key);
                        self.accounts.key_revision += 1;
                        self.changes.told.push(Notice {
                            title: UsersCard::API_KEY_RENEWED.to_owned(),
                            words: UsersCard::API_KEY_RENEWED_WORDS.to_owned(),
                        });
                    } else if let Some(slot) = show.and_then(|slot| slot.upgrade()) {
                        let _ = slot.set(key);
                    }
                    Ok(())
                } else {
                    self.lost_user_answer(id, caller);
                    return;
                }
            }

            Ok(_) => {
                if method == ResetPassword::METHOD {
                    self.changes.told.push(Notice {
                        title: UsersCard::PASSWORD_CHANGED.to_owned(),
                        words: UserForm::STAYS.to_owned(),
                    });
                } else {
                    self.users_changed();
                }
                Ok(())
            }
        };

        self.settle(id, caller, result.map(|()| "ok".into()));
    }

    pub(super) fn lost_user_answer(&mut self, id: i64, caller: Box<dyn Settle>) {
        if caller.method() == RenewApiKey::METHOD {
            self.accounts.key_revision += 1;
            self.changes.told.push(Notice {
                title: UsersCard::API_KEY_MAY_HAVE_CHANGED.to_owned(),
                words: UsersCard::API_KEY_MAY_HAVE_CHANGED_WORDS.to_owned(),
            });
        }

        self.settle(id, caller, Err(CallError::Lost));
    }
}
