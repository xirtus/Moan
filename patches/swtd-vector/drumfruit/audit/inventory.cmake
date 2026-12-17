# Include from the end of the upstream CMakeLists.txt in a temporary test checkout.
juce_add_console_app(FruitInventory PRODUCT_NAME "FruitInventory")
set(probe_sources ${DRUMFRUIT_SOURCES})
list(REMOVE_ITEM probe_sources src/ui/Studio.cpp)
target_sources(FruitInventory PRIVATE "${CMAKE_CURRENT_LIST_DIR}/inventory.cpp" ${probe_sources})
target_include_directories(FruitInventory PRIVATE dsp src swtd-remote swtd-drag)
target_compile_definitions(FruitInventory PRIVATE JUCE_WEB_BROWSER=0 JUCE_USE_CURL=0 JUCE_STANDALONE_APPLICATION=1 JucePlugin_Build_Standalone=0)
target_link_libraries(FruitInventory PRIVATE DrumfruitData juce::juce_audio_utils juce::juce_recommended_config_flags)
