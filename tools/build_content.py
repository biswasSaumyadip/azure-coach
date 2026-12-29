import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import write_lessons
import lessons_rest  # noqa: F401
import lessons_rest2  # noqa: F401

write_lessons.write_all()
print("headings", len(write_lessons.LESSONS))
