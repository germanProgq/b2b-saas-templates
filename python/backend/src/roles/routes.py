from fastapi import APIRouter, Depends
from sqlalchemy import select
from sqlalchemy.orm import Session, selectinload

from common.dependencies import require_auth
from common.utils.serializers import model_to_dict
from database.models import Role
from database.session import get_db

router = APIRouter(dependencies=[Depends(require_auth)])


@router.get("")
def list_roles(db: Session = Depends(get_db)) -> dict:
    roles = db.scalars(select(Role).options(selectinload(Role.permissions)).order_by(Role.name)).all()
    return {
        "items": [
            {**model_to_dict(role), "permissions": [model_to_dict(permission) for permission in role.permissions]}
            for role in roles
        ]
    }

