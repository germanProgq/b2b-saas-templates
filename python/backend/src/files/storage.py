from pathlib import Path

from common.errors.app_error import AppError
from common.utils.crypto import create_secret
from config.env import settings
from database.models import File


class LocalStorageDriver:
    name = "local"

    def __init__(self) -> None:
        self.root = Path(settings.local_upload_dir).resolve()

    def put(self, organization_id: str, filename: str, content: bytes) -> tuple[str, str]:
        safe_name = "".join(char if char.isalnum() or char in "._-" else "_" for char in filename)
        storage_key = f"{organization_id}/{create_secret('file')}-{safe_name}"
        absolute_path = self.root / storage_key
        absolute_path.parent.mkdir(parents=True, exist_ok=True)
        absolute_path.write_bytes(content)
        return self.name, storage_key

    def signed_url(self, file: File) -> str:
        return f"/v1/organizations/{file.organization_id}/files/{file.id}/download"

    def local_path(self, file: File) -> Path:
        return self.root / file.storage_key


class S3StorageDriver:
    name = "s3"

    def put(self, organization_id: str, filename: str, content: bytes) -> tuple[str, str]:
        raise AppError(501, "s3_not_implemented", "Add an S3/R2 SDK implementation here")

    def signed_url(self, file: File) -> str:
        raise AppError(501, "s3_not_implemented", "Add an S3/R2 signed URL implementation here")


storage_driver = S3StorageDriver() if settings.storage_driver == "s3" else LocalStorageDriver()

