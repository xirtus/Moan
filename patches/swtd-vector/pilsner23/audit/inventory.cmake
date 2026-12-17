# Include from the end of the upstream CMakeLists.txt in a temporary test checkout.
juce_add_console_app(PilsnerInventory PRODUCT_NAME "PilsnerInventory")
set(probe_sources ${PILSNER23_SOURCES})
list(REMOVE_ITEM probe_sources src/ui/Panel.cpp)
target_sources(PilsnerInventory PRIVATE "${CMAKE_CURRENT_LIST_DIR}/inventory.cpp" ${probe_sources})
target_include_directories(PilsnerInventory PRIVATE dsp src)
target_compile_definitions(PilsnerInventory PRIVATE JUCE_WEB_BROWSER=0 JUCE_USE_CURL=0 JUCE_STANDALONE_APPLICATION=1 JucePlugin_Build_Standalone=0)
target_link_libraries(PilsnerInventory PRIVATE PilsnerData juce::juce_audio_utils juce::juce_recommended_config_flags)
