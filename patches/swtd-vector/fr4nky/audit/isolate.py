"""Test checkout only. Redirect FR4NKY settings and rewards inside a private test directory."""
from pathlib import Path
import sys
root=Path(sys.argv[1])
for name in ('PluginProcessor.cpp','Loot.h','WindowSize.h'):
    p=root/name
    s=p.read_text().replace('juce::File::getSpecialLocation(juce::File::userApplicationDataDirectory)', 'juce::File::getCurrentWorkingDirectory().getChildFile("test-settings")')
    p.write_text(s)
