# The IF-20 as a VST3 plug-in: clap-wrapper's MIT VST3 wrapper around the CLAP bundle,
# built against Steinberg's MIT-licensed VST3 SDK v3.8.1_build_84 (zero GPLv3 vst3-sys).
#
# Self-contained on all three platforms:
#   - macOS:          embeds IF-20.clap in Contents/PlugIns/IF-20.clap (clap-wrapper's
#                     MACOS_EMBEDDED_CLAP_LOCATION).
#   - Linux/Windows:  embeds IF-20.clap in Contents/Resources/IF-20.clap and loads it from
#                     inside the bundle via embedded_clap_entry.cpp (STATICALLY_LINKED_CLAP_ENTRY).
#
# Configure with -DVST3_SDK_ROOT=/path/to/vst3sdk (or env VST3_SDK_DIR), -DIF20_VERSION=<ver>,
# and -DIF20_CLAP=/path/to/IF-20.clap (CLAP_WRAPPER_ROOT / CLAP_SDK_ROOT default to the
# staged third_party/kit/ and honour CLAP_WRAPPER_DIR / CLAP_SDK_DIR env overrides).
cmake_minimum_required(VERSION 3.27)
cmake_policy(SET CMP0091 NEW)
if(APPLE)
    set(CMAKE_OSX_DEPLOYMENT_TARGET 11.0 CACHE STRING "")
endif()
if(WIN32)
    set(CMAKE_MSVC_RUNTIME_LIBRARY "MultiThreaded$<$<CONFIG:Debug>:Debug>")
endif()
set(CMAKE_CXX_STANDARD 17)
set(CMAKE_POSITION_INDEPENDENT_CODE ON)
set(CMAKE_CXX_VISIBILITY_PRESET hidden)
set(CMAKE_VISIBILITY_INLINES_HIDDEN ON)

set(IF20_VERSION "0.1.0" CACHE STRING "IF-20 version")
project(if20-vst3 VERSION ${IF20_VERSION} LANGUAGES C CXX)
if(APPLE)
    enable_language(OBJC OBJCXX)
endif()

get_filename_component(IF20_THIRD_PARTY "${CMAKE_CURRENT_LIST_DIR}/../../../../third_party/kit" ABSOLUTE)
set(_default_clap_wrapper "${IF20_THIRD_PARTY}/clap-wrapper")
if(DEFINED ENV{CLAP_WRAPPER_DIR} AND NOT "$ENV{CLAP_WRAPPER_DIR}" STREQUAL "")
    set(_default_clap_wrapper "$ENV{CLAP_WRAPPER_DIR}")
endif()
set(_default_clap_sdk "${IF20_THIRD_PARTY}/clap")
if(DEFINED ENV{CLAP_SDK_DIR} AND NOT "$ENV{CLAP_SDK_DIR}" STREQUAL "")
    set(_default_clap_sdk "$ENV{CLAP_SDK_DIR}")
endif()
set(_default_vst3_sdk "")
if(DEFINED ENV{VST3_SDK_DIR} AND NOT "$ENV{VST3_SDK_DIR}" STREQUAL "")
    set(_default_vst3_sdk "$ENV{VST3_SDK_DIR}")
endif()

set(CLAP_WRAPPER_ROOT "${_default_clap_wrapper}" CACHE PATH "clap-wrapper's sources")
set(CLAP_SDK_ROOT "${_default_clap_sdk}" CACHE PATH "the CLAP headers")
set(VST3_SDK_ROOT "${_default_vst3_sdk}" CACHE PATH "Steinberg VST3 SDK v3.8.1_build_84 (MIT) checkout")
set(IF20_CLAP "" CACHE PATH "Built IF-20.clap bundle/binary to embed inside IF-20.vst3")

if(NOT EXISTS "${CLAP_WRAPPER_ROOT}/CMakeLists.txt")
    message(FATAL_ERROR "if20-vst3: CLAP_WRAPPER_ROOT (${CLAP_WRAPPER_ROOT}) does not contain clap-wrapper")
endif()
if(NOT EXISTS "${CLAP_SDK_ROOT}/include/clap/clap.h")
    message(FATAL_ERROR "if20-vst3: CLAP_SDK_ROOT (${CLAP_SDK_ROOT}) does not contain CLAP headers")
endif()
if(NOT EXISTS "${VST3_SDK_ROOT}/public.sdk/source/main/pluginfactory.cpp")
    message(FATAL_ERROR "if20-vst3: VST3_SDK_ROOT (${VST3_SDK_ROOT}) must point to Steinberg VST3 SDK v3.8.1_build_84 (MIT)")
endif()
if(NOT EXISTS "${IF20_CLAP}")
    message(FATAL_ERROR "if20-vst3: IF20_CLAP (${IF20_CLAP}) does not exist; build IF-20.clap first so IF-20.vst3 is self-contained")
endif()

add_subdirectory(${CLAP_WRAPPER_ROOT} clap-wrapper EXCLUDE_FROM_ALL)

add_library(if20-vst3 MODULE)
set(IF20_VST3_ARGS
    TARGET if20-vst3
    OUTPUT_NAME "IF-20"
    SUPPORTS_ALL_NOTE_EXPRESSIONS TRUE
    # Hex encoding of b"IdleFoundryIF20!" (legacy VST3 class ID preserved)
    SINGLE_PLUGIN_TUID "49646C65466F756E6472794946323021"
    BUNDLE_IDENTIFIER "com.idlefoundry.if-20.vst3"
    BUNDLE_VERSION "${IF20_VERSION}"
    WINDOWS_FOLDER_VST3 TRUE
)
if(APPLE)
    list(APPEND IF20_VST3_ARGS MACOS_EMBEDDED_CLAP_LOCATION "${IF20_CLAP}")
endif()
target_add_vst3_wrapper(${IF20_VST3_ARGS})

# Bridge clap-wrapper's `iid` usage in wrapasvst3.h with VST3 SDK v3.8.1_build_84's `_iid`.
if(MSVC)
    set(_vst3_compat_flag "/FI${CMAKE_CURRENT_LIST_DIR}/vst3sdk_compat.h")
else()
    set(_vst3_compat_flag "-include" "${CMAKE_CURRENT_LIST_DIR}/vst3sdk_compat.h")
endif()
set_source_files_properties(
    "${CLAP_WRAPPER_ROOT}/src/wrapasvst3.cpp"
    "${CLAP_WRAPPER_ROOT}/src/wrapasvst3_entry.cpp"
    PROPERTIES COMPILE_OPTIONS "${_vst3_compat_flag}"
)

if(NOT APPLE)
    target_compile_definitions(clap-wrapper-shared-detail PRIVATE STATICALLY_LINKED_CLAP_ENTRY=1)
    target_sources(if20-vst3 PRIVATE "${CMAKE_CURRENT_LIST_DIR}/embedded_clap_entry.cpp")
    target_compile_definitions(if20-vst3 PRIVATE EMBEDDED_CLAP_FILENAME="IF-20.clap")
    add_custom_command(TARGET if20-vst3 POST_BUILD
        COMMAND ${CMAKE_COMMAND} -E make_directory "$<TARGET_FILE_DIR:if20-vst3>/../Resources"
        COMMAND ${CMAKE_COMMAND} -E copy "${IF20_CLAP}" "$<TARGET_FILE_DIR:if20-vst3>/../Resources/IF-20.clap"
        COMMENT "Embedding IF-20.clap inside IF-20.vst3/Contents/Resources/"
    )
endif()
