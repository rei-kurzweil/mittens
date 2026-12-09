# Multiplayer latency replay

Compare authoritative host objects and their client copies under the same
recorded path at 0, 80 and 100 ms of one-way latency. Start with raw and blended
root poses at 20 Hz. Measure mean and maximum pose error, frame-to-frame
displacement, and response after hard stops and turns. Keep fixed latency
separate from packet jitter, drops and ordering. Follow up with the actual
Subway Station pair and include the train, pickup and an inventory handoff.
Record whether any live latency setting reports one-way delay or round-trip time.

## Initial replay

At 2 m/s and a 20 Hz send rate, the 100 Hz receiver's largest steady-motion
frame step was 10 cm raw and 2 cm blended at both 80 and 100 ms. Mean
position error was 20 cm raw and 14 cm blended at 80 ms, and 24 cm raw and
18 cm blended at 100 ms. Both settled at the final position after stopping.
This test injects delayed samples into the receiver's frame loop.
