# NetGem

Netgem is a collection of libraries and binaries for creating and interacting with virtual devices over the internet. Its target application is in remote gaming and interactive twitch chat, but could also be used for robotics.

## no_std support
I'd really like to make the server no_std, to help with support on weird environments like robots, but I'm not sure how to do that with all the `io` and `async` going on. Hit me up if you know how to do that. 

## Crates
In order to optimize compilation times, binary size, and modularity, this project makes use of cargo-workspaces, despite being fairly small. 
 - api: Definitions of types for interacting with the server. 
 - platform: Implementations of virtual device creation for Linux, Windows, and MacOS. 
 - server: Websocket/WebRTC binary that can be connected to remotely.
