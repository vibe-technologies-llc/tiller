use std::sync::Arc;

use tiller_protocol::{
    Call, Notification, Secret,
    calls::access::{
        AccessAction, AccessInfo, CreateUser, DeleteUser, GetAccessInfo, GetApiKey,
        GetOneShotToken, GetUser, ListUsers, LogIn, LogOut, LoggedIn, PrinterProof, ProveIdentity,
        RefreshToken, RenewApiKey, ResetPassword, TokenRefreshed, UserChanged, UserInfo, Username,
        Users,
    },
};

use crate::{
    ApiError, Context, Registry, RegistryError, Route,
    access::{AccessError, Moment, SOURCE, Session},
};

const LDAP: &str = "ldap";

pub fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.add(
        ProveIdentity::METHOD,
        Some(Route::post("/tiller/access/prove_identity")),
        prove_identity,
    )?;
    registry.add(LogIn::METHOD, Some(Route::post("/access/login")), log_in)?;
    registry.add(LogOut::METHOD, Some(Route::post("/access/logout")), log_out)?;
    registry.add(
        RefreshToken::METHOD,
        Some(Route::post("/access/refresh_jwt")),
        refresh,
    )?;
    registry.add(GetUser::METHOD, Some(Route::get("/access/user")), get_user)?;
    registry.add(
        CreateUser::METHOD,
        Some(Route::post("/access/user")),
        create_user,
    )?;
    registry.add(
        DeleteUser::METHOD,
        Some(Route::delete("/access/user")),
        delete_user,
    )?;
    registry.add(
        ListUsers::METHOD,
        Some(Route::get("/access/users/list")),
        list_users,
    )?;
    registry.add(
        ResetPassword::METHOD,
        Some(Route::post("/access/user/password")),
        reset_password,
    )?;
    registry.add(
        GetOneShotToken::METHOD,
        Some(Route::get("/access/oneshot_token")),
        one_shot_token,
    )?;
    registry.add(
        GetAccessInfo::METHOD,
        Some(Route::get("/access/info")),
        info,
    )?;
    registry.add(
        GetApiKey::METHOD,
        Some(Route::get("/access/api_key")),
        get_api_key,
    )?;
    registry.add(
        RenewApiKey::METHOD,
        Some(Route::post("/access/api_key")),
        renew_api_key,
    )
}

fn refuse_other_sources(source: Option<&str>) -> Result<(), AccessError> {
    match source.map(str::to_lowercase).as_deref() {
        None | Some(SOURCE) => Ok(()),
        Some(LDAP) => Err(AccessError::NoLdap),
        Some(_) => Err(AccessError::UnknownSource),
    }
}

fn logged_in(session: Session, action: AccessAction) -> LoggedIn {
    LoggedIn {
        username: session.username,
        token: session.access_token,
        refresh_token: session.refresh_token,
        action,
        source: SOURCE.to_owned(),
    }
}

async fn log_in(context: Context, asked: LogIn) -> Result<LoggedIn, ApiError> {
    let Context {
        app,
        visitor,
        connection,
        ..
    } = context;
    let now = Moment::now();
    let its_own_connection =
        connection.filter(|connection| Arc::ptr_eq(&connection.visitor(), &visitor));

    refuse_other_sources(asked.source.as_deref())?;

    let verified = app
        .access()
        .verify(&visitor, asked.username, asked.password, now)
        .await?;

    let signing_in = app.clone();
    let session = app
        .store()
        .write(move |store| signing_in.access().sign_in(store, &verified, now.clock))
        .await?;

    tracing::info!(address = %visitor.address(), user = session.username, "somebody signed in");

    if let Some(connection) = its_own_connection {
        app.connections()
            .welcome(&connection, session.visitor(&visitor))?;
    }

    Ok(logged_in(session, AccessAction::UserLoggedIn))
}

async fn log_out(context: Context, _asked: LogOut) -> Result<UserChanged, ApiError> {
    let username = context.app.access().name_of(&context.visitor)?;
    let app = context.app.clone();

    context
        .app
        .store()
        .write(move |store| {
            let user = Username {
                username: username.clone(),
            };

            app.access().sign_out(store, &username, || {
                app.notify(&Notification::UserLoggedOut { user });
            })?;

            Ok(UserChanged {
                username,
                action: AccessAction::UserLoggedOut,
            })
        })
        .await
}

async fn refresh(context: Context, asked: RefreshToken) -> Result<TokenRefreshed, ApiError> {
    let (username, token) = context
        .app
        .access()
        .refresh(&asked.refresh_token, Moment::now())?;

    Ok(TokenRefreshed {
        username,
        token,
        source: SOURCE.to_owned(),
        action: AccessAction::UserJwtRefresh,
    })
}

async fn get_user(context: Context, _asked: GetUser) -> Result<UserInfo, ApiError> {
    Ok(context.app.access().user_behind(&context.visitor)?)
}

async fn create_user(context: Context, asked: CreateUser) -> Result<LoggedIn, ApiError> {
    let app = context.app.clone();
    let now = Moment::now();

    app.access().may_be_created(&asked.username)?;

    let password_hash = app.access().hash(&context.visitor, asked.password).await?;

    let session = context
        .app
        .store()
        .write(move |store| {
            let session = app
                .access()
                .create(store, &asked.username, password_hash, now.clock)?;

            app.notify(&Notification::UserCreated {
                user: Username {
                    username: session.username.clone(),
                },
            });

            Ok(session)
        })
        .await?;

    Ok(logged_in(session, AccessAction::UserCreated))
}

async fn delete_user(context: Context, asked: DeleteUser) -> Result<UserChanged, ApiError> {
    let app = context.app.clone();
    let username = asked.username;

    if app.access().user_behind(&context.visitor)?.username == username {
        return Err(AccessError::OwnUser(username).into());
    }

    context
        .app
        .store()
        .write(move |store| {
            let user = Username {
                username: username.clone(),
            };

            app.access().delete(store, &username, || {
                app.notify(&Notification::UserDeleted { user });
            })?;

            Ok(UserChanged {
                username,
                action: AccessAction::UserDeleted,
            })
        })
        .await
}

async fn list_users(context: Context, _asked: ListUsers) -> Result<Users, ApiError> {
    Ok(Users {
        users: context.app.access().users(),
    })
}

async fn reset_password(context: Context, asked: ResetPassword) -> Result<UserChanged, ApiError> {
    let app = context.app.clone();
    let username = app.access().name_of(&context.visitor)?;

    let verified = app
        .access()
        .verify(
            &context.visitor,
            username.clone(),
            asked.password,
            Moment::now(),
        )
        .await
        .map_err(|error| match error {
            AccessError::WrongCredentials => AccessError::WrongPassword,
            error => error,
        })?;
    let password_hash = app
        .access()
        .hash(&context.visitor, asked.new_password)
        .await?;

    context
        .app
        .store()
        .write(move |store| {
            app.access()
                .change_password(store, &verified, password_hash)
        })
        .await?;

    Ok(UserChanged {
        username,
        action: AccessAction::UserPasswordReset,
    })
}

async fn one_shot_token(context: Context, _asked: GetOneShotToken) -> Result<Secret, ApiError> {
    Ok(context
        .app
        .access()
        .issue_one_shot_token(&context.visitor, Moment::now())?)
}

async fn info(context: Context, _asked: GetAccessInfo) -> Result<AccessInfo, ApiError> {
    Ok(context.app.access().info_for(&context.visitor))
}

async fn get_api_key(context: Context, _asked: GetApiKey) -> Result<Secret, ApiError> {
    Ok(context.app.access().api_key())
}

async fn renew_api_key(context: Context, _asked: RenewApiKey) -> Result<Secret, ApiError> {
    let app = context.app.clone();

    context
        .app
        .store()
        .write(move |store| app.access().renew_api_key(store))
        .await
}

async fn prove_identity(context: Context, asked: ProveIdentity) -> Result<PrinterProof, ApiError> {
    let app = &context.app;

    app.access()
        .prove_identity(
            app.store(),
            app.limits(),
            &context.visitor,
            &asked,
            Moment::now(),
        )
        .await
}
