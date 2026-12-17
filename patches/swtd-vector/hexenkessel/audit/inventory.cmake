# Include from the end of the upstream CMakeLists.txt in a temporary test checkout.
juce_add_console_app(HexInventory PRODUCT_NAME "HexInventory")
set(probe_sources ${HEXENKESSEL_SOURCES})
list(REMOVE_ITEM probe_sources src/ui/Studio.cpp)
target_sources(HexInventory PRIVATE "${CMAKE_CURRENT_LIST_DIR}/inventory.cpp" ${probe_sources})
target_include_directories(HexInventory PRIVATE dsp src swtd-remote swtd-drag)
target_compile_definitions(HexInventory PRIVATE JUCE_WEB_BROWSER=0 JUCE_USE_CURL=0 JUCE_STANDALONE_APPLICATION=1 JucePlugin_Build_Standalone=0)
target_link_libraries(HexInventory PRIVATE HexenkesselData juce::juce_audio_utils juce::juce_recommended_config_flags)
