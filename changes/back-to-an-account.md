- **A task goes back to an account that has room again.** An account that refused one attempt of a task for a limit was
  left alone for the rest of that task, also after the limit was over, unless the task had come to wait for an account
  (`capacity_wait_s`). Now, once another attempt of the task has failed its check, the next one may go there again when
  the refusal is over.
