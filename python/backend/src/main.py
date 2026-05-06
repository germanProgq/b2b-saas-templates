import uvicorn

from app import create_app
from config.env import settings


if __name__ == "__main__":
    uvicorn.run(create_app(), host="0.0.0.0", port=settings.port)

