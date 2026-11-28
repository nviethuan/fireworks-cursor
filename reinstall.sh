#!/usr/bin/env bash

rm -rf /Applications/MacFireworks.app
ditto dist/MacFireworks.app /Applications/MacFireworks.app
open /Applications/MacFireworks.app
