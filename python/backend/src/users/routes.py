from fastapi import APIRouter, Depends
from sqlalchemy.orm import Session

from common.dependencies import AuthContext, require_user
from common.utils.serializers import public_user
from common.validation.validate import ApiModel
from database.models import UserStatus
from database.session import get_db

router = APIRouter()


class UpdateMeRequest(ApiModel):
    name: str | None = None
    preferences: dict | None = None
    status: UserStatus | None = None


@router.get("/me")
def me(principal: AuthContext = Depends(require_user)) -> dict:
    return public_user(principal.user)


@router.patch("/me")
def update_me(
    payload: UpdateMeRequest,
    principal: AuthContext = Depends(require_user),
    db: Session = Depends(get_db),
) -> dict:
    user = principal.user
    if payload.name is not None:
        user.name = payload.name
    if payload.preferences is not None:
        user.preferences = payload.preferences
    if payload.status is not None:
        user.status = payload.status
    db.commit()
    db.refresh(user)
    return public_user(user)

