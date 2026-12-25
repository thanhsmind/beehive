# Task runner

A sample project for the acceptance journeys. A user starts a task, the machine stops the task, and the user resumes it.

    python3 app/tasks.py --store <dir> start <task> [--interrupt]
    python3 app/tasks.py --store <dir> resume <task>
    python3 app/tasks.py --store <dir> results <task>
