from fastapi import APIRouter, Depends
from pydantic import EmailStr, Field
from sqlalchemy.orm import Session

from auth import service
from common.dependencies import AuthContext, require_user
from common.validation.validate import ApiModel
from database.session import get_db

router = APIRouter()


class SignupRequest(ApiModel):
    email: EmailStr
    password: str = Field(min_length=8)
    name: str | None = None
    organization_name: str = Field(min_length=1, alias="organizationName")


class LoginRequest(ApiModel):
    email: EmailStr
    password: str = Field(min_length=1)


class PasswordResetRequest(ApiModel):
    email: EmailStr


class PasswordResetConfirmRequest(ApiModel):
    token: str = Field(min_length=1)
    password: str = Field(min_length=8)


class EmailVerificationRequest(ApiModel):
    token: str = Field(min_length=1)


@router.post("/signup", status_code=201)
def signup(payload: SignupRequest, db: Session = Depends(get_db)) -> dict:
    return service.signup(
        db,
        email=payload.email,
        password=payload.password,
        name=payload.name,
        organization_name=payload.organization_name,
    )


@router.post("/login")
def login(payload: LoginRequest, db: Session = Depends(get_db)) -> dict:
    return service.login(db, email=payload.email, password=payload.password)


@router.get("/session")
def get_session(principal: AuthContext = Depends(require_user), db: Session = Depends(get_db)) -> dict:
    return service.session(db, principal.user.id)


@router.post("/password-reset/request")
def request_password_reset(_payload: PasswordResetRequest) -> dict:
    return {"accepted": True}


@router.post("/password-reset/confirm")
def confirm_password_reset(_payload: PasswordResetConfirmRequest) -> dict:
    return {"accepted": True}


@router.post("/email-verification/confirm")
def confirm_email_verification(_payload: EmailVerificationRequest) -> dict:
    return {"accepted": True}

