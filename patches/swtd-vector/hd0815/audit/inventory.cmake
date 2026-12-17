# Include from the end of the upstream CMakeLists.txt in a temporary test checkout.
juce_add_console_app(HdInventory PRODUCT_NAME "HdInventory")
set(probe_sources ${HD0815_SOURCES})
target_sources(HdInventory PRIVATE "${CMAKE_CURRENT_LIST_DIR}/inventory.cpp" ${probe_sources})
target_include_directories(HdInventory PRIVATE dsp src swtd-drag)
target_compile_definitions(HdInventory PRIVATE JUCE_WEB_BROWSER=0 JUCE_USE_CURL=0 JUCE_STANDALONE_APPLICATION=1 JucePlugin_Build_Standalone=0)
target_link_libraries(HdInventory PRIVATE Hd0815Data juce::juce_audio_utils juce::juce_recommended_config_flags)
