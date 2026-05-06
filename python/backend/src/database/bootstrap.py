from database.models import Base
from database.seed import seed_defaults
from database.session import SessionLocal, engine


def bootstrap_database() -> None:
    Base.metadata.create_all(bind=engine)
    db = SessionLocal()
    try:
        seed_defaults(db)
    finally:
        db.close()

