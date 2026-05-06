from datetime import UTC, datetime

from sqlalchemy import select
from sqlalchemy.orm import Session, selectinload

from audit_logs.service import record_audit_log
from common.errors.app_error import AppError
from common.utils.crypto import create_access_token, hash_password, slugify, verify_password
from common.utils.serializers import model_to_dict, public_user
from database.models import Organization, OrganizationMember, Role, User, UserStatus


def _unique_organization_slug(db: Session, name: str) -> str:
    base = slugify(name)
    slug = base
    suffix = 1
    while db.scalar(select(Organization.id).where(Organization.slug == slug)):
        suffix += 1
        slug = f"{base}-{suffix}"
    return slug


def signup(db: Session, email: str, password: str, organization_name: str, name: str | None = None) -> dict:
    email = email.lower()
    if db.scalar(select(User.id).where(User.email == email)):
        raise AppError(409, "email_in_use", "A user with this email already exists")

    owner_role = db.scalar(select(Role).where(Role.name == "owner"))
    if owner_role is None:
        raise AppError(500, "roles_not_seeded", "Default roles are missing. Run python scripts/seed.py.")

    user = User(email=email, password_hash=hash_password(password), name=name)
    organization = Organization(name=organization_name, slug=_unique_organization_slug(db, organization_name))
    db.add_all([user, organization])
    db.flush()

    db.add(
        OrganizationMember(
            user_id=user.id,
            organization_id=organization.id,
            role_id=owner_role.id,
        )
    )
    record_audit_log(
        db,
        organization_id=organization.id,
        user_id=user.id,
        action="auth.signup",
        entity_type="organization",
        entity_id=organization.id,
    )
    db.commit()
    db.refresh(user)
    db.refresh(organization)

    return {
        "user": public_user(user),
        "organization": model_to_dict(organization),
        "token": create_access_token(user.id, user.email),
    }


def login(db: Session, email: str, password: str) -> dict:
    user = db.scalar(select(User).where(User.email == email.lower()))
    if user is None or not user.password_hash:
        raise AppError(401, "invalid_credentials", "Invalid email or password")

    if not verify_password(password, user.password_hash) or user.status != UserStatus.ACTIVE:
        raise AppError(401, "invalid_credentials", "Invalid email or password")

    user.last_login_at = datetime.now(UTC)
    db.commit()
    db.refresh(user)

    return {"user": public_user(user), "token": create_access_token(user.id, user.email)}


def session(db: Session, user_id: str) -> dict:
    user = db.get(User, user_id)
    if user is None:
        raise AppError(404, "user_not_found", "User not found")

    memberships = db.scalars(
        select(OrganizationMember)
        .options(selectinload(OrganizationMember.organization), selectinload(OrganizationMember.role))
        .where(OrganizationMember.user_id == user_id)
    ).all()

    return {
        **public_user(user),
        "memberships": [
            {
                **model_to_dict(membership),
                "organization": model_to_dict(membership.organization),
                "role": model_to_dict(membership.role),
            }
            for membership in memberships
        ],
    }

