from decimal import Decimal

from sqlalchemy import select
from sqlalchemy.orm import Session

from database.models import Permission, Plan, Role


PERMISSIONS = [
    "organization:read",
    "organization:write",
    "members:read",
    "members:write",
    "roles:read",
    "billing:read",
    "billing:write",
    "usage:read",
    "usage:write",
    "ai:run",
    "prompts:read",
    "prompts:write",
    "files:read",
    "files:write",
    "jobs:read",
    "jobs:write",
    "api_keys:read",
    "api_keys:write",
    "webhooks:read",
    "webhooks:write",
    "audit_logs:read",
    "emails:read",
    "emails:write",
]

ROLE_PERMISSIONS = {
    "owner": PERMISSIONS,
    "admin": [permission for permission in PERMISSIONS if permission != "billing:write"],
    "member": [
        "organization:read",
        "members:read",
        "usage:read",
        "ai:run",
        "prompts:read",
        "files:read",
        "files:write",
        "jobs:read",
        "jobs:write",
        "webhooks:read",
    ],
    "viewer": [
        "organization:read",
        "members:read",
        "usage:read",
        "prompts:read",
        "files:read",
        "jobs:read",
        "webhooks:read",
        "audit_logs:read",
    ],
}

PLANS = [
    {
        "name": "starter",
        "monthly_price_usd": Decimal("49.00"),
        "limits": {"seats": 5, "aiTokens": 1_000_000, "storageGb": 10, "apiCalls": 50_000},
    },
    {
        "name": "pro",
        "monthly_price_usd": Decimal("199.00"),
        "limits": {"seats": 25, "aiTokens": 10_000_000, "storageGb": 100, "apiCalls": 500_000},
    },
]


def seed_defaults(db: Session) -> None:
    permissions_by_key: dict[str, Permission] = {}

    for key in PERMISSIONS:
        permission = db.scalar(select(Permission).where(Permission.key == key))
        if permission is None:
            permission = Permission(key=key, description=key.replace(":", " ").replace("_", " "))
            db.add(permission)
            db.flush()
        permissions_by_key[key] = permission

    for role_name, permission_keys in ROLE_PERMISSIONS.items():
        role = db.scalar(select(Role).where(Role.name == role_name))
        if role is None:
            role = Role(name=role_name, description=f"{role_name} role")
            db.add(role)
            db.flush()
        role.permissions = [permissions_by_key[key] for key in permission_keys]

    for plan_data in PLANS:
        plan = db.scalar(select(Plan).where(Plan.name == plan_data["name"]))
        if plan is None:
            db.add(Plan(**plan_data))
        else:
            plan.monthly_price_usd = plan_data["monthly_price_usd"]
            plan.limits = plan_data["limits"]

    db.commit()

