use crate::models::schema::signup_checks;
use diesel::prelude::*;
use thiserror::Error;
use uuid::Uuid;

#[derive(Error, Debug)]
pub enum SignupCheckError {
    #[error("Database error: {0}")]
    DatabaseError(#[from] diesel::result::Error),
}

#[derive(Queryable, Identifiable, Clone, Debug, PartialEq, Eq)]
#[diesel(primary_key(user_id))]
#[diesel(table_name = signup_checks)]
pub struct SignupCheck {
    pub user_id: Uuid,
    pub outcome: String,
}

#[cfg(test)]
impl SignupCheck {
    pub fn get_by_user_id(
        conn: &mut PgConnection,
        lookup_user_id: Uuid,
    ) -> Result<Option<Self>, SignupCheckError> {
        signup_checks::table
            .filter(signup_checks::user_id.eq(lookup_user_id))
            .first::<Self>(conn)
            .optional()
            .map_err(SignupCheckError::DatabaseError)
    }
}

#[derive(Insertable)]
#[diesel(table_name = signup_checks)]
pub struct NewSignupCheck {
    pub user_id: Uuid,
    pub outcome: String,
}

impl NewSignupCheck {
    pub fn new(user_id: Uuid, outcome: impl Into<String>) -> Self {
        Self {
            user_id,
            outcome: outcome.into(),
        }
    }

    pub fn insert(&self, conn: &mut PgConnection) -> Result<SignupCheck, SignupCheckError> {
        diesel::insert_into(signup_checks::table)
            .values(self)
            .get_result::<SignupCheck>(conn)
            .map_err(SignupCheckError::DatabaseError)
    }
}
