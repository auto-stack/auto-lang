# Chapter 11: Async

Use `future.wait` to get the value of an asynchronous operation. A pending Future suspends the current execution chain. Other ready chains keep running, and the waiting chain resumes when the result is ready.


<Listing file="ch11-async/01_async_fn.at" caption="Async Functions — ~T return type for async" />


<Listing file="ch11-async/02_concurrent.at" caption="Waiting for multiple asynchronous results" />


<Listing file="ch11-async/03_timeout.at" caption="Timeout — Limiting async operation duration" />


<Listing file="ch11-async/04_channel.at" caption="Channels — Message passing between tasks" />


<Listing file="ch11-async/05_actor.at" caption="Actor Pattern — Encapsulated state with message handling" />


<Listing file="ch11-async/06_async_main.at" caption="Async Main — Entry point for async programs" />

