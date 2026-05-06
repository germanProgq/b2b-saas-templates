from datetime import UTC, datetime
from email.message import EmailMessage
import smtplib

from sqlalchemy.orm import Session

from config.env import settings
from database.models import Email, EmailStatus


def queue_email(
    db: Session,
    to: str,
    subject: str,
    template: str,
    payload: dict | None = None,
    organization_id: str | None = None,
    user_id: str | None = None,
) -> Email:
    email = Email(
        organization_id=organization_id,
        user_id=user_id,
        to=to,
        subject=subject,
        template=template,
        payload=payload,
        status=EmailStatus.QUEUED,
    )
    db.add(email)
    db.commit()
    db.refresh(email)
    return email


def send_email(db: Session, email: Email) -> Email:
    if not settings.smtp_host:
        return email

    message = EmailMessage()
    message["From"] = str(settings.email_from)
    message["To"] = email.to
    message["Subject"] = email.subject
    message.set_content(f"Template: {email.template}\n\nPayload:\n{email.payload or {}}")

    try:
        with smtplib.SMTP(settings.smtp_host, settings.smtp_port) as smtp:
            smtp.starttls()
            if settings.smtp_user and settings.smtp_pass:
                smtp.login(settings.smtp_user, settings.smtp_pass)
            smtp.send_message(message)
        email.status = EmailStatus.SENT
        email.sent_at = datetime.now(UTC)
        email.error = None
    except Exception as exc:
        email.status = EmailStatus.FAILED
        email.error = str(exc)

    db.commit()
    db.refresh(email)
    return email

