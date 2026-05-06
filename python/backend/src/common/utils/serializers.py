from datetime import date, datetime
from decimal import Decimal
from enum import Enum
from typing import Any


def serialize(value: Any) -> Any:
    if isinstance(value, (datetime, date)):
        return value.isoformat()
    if isinstance(value, Decimal):
        return float(value)
    if isinstance(value, Enum):
        return value.value
    if isinstance(value, list):
        return [serialize(item) for item in value]
    if isinstance(value, dict):
        return {key: serialize(item) for key, item in value.items()}
    if hasattr(value, "__table__"):
        return model_to_dict(value)
    return value


def model_to_dict(model: Any, exclude: set[str] | None = None) -> dict[str, Any]:
    exclude = exclude or set()
    output: dict[str, Any] = {}
    for column in model.__table__.columns:
        if column.name in exclude or column.key in exclude:
            continue
        attr_name = "metadata_" if column.name == "metadata" and hasattr(model, "metadata_") else column.key
        output[column.name] = serialize(getattr(model, attr_name))
    return output


def public_user(user: Any) -> dict[str, Any]:
    return model_to_dict(user, exclude={"password_hash"})
