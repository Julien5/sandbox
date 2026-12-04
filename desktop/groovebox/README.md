# The Plan

This music synthesis application combines the following components:
- a synthesizer, 
- a drum machine, 
- a sequencer, and
- a mixer.
It receives input signal from a midi controller. 
These signals are used to modify one of the components, start/stop playback or live recording, etc.

The has two main components 
- backend: in rust 
- frontend: in flutter
The two components are connected by flutter_rust_bridge.

## Backend 

We need (in addition to the main thread) two threads:
- The midi thread to receive midi events from the midi controller. It is created in `backend/src/midi/mod.rs`.
- The audio thread to send audio samples (cpal).








