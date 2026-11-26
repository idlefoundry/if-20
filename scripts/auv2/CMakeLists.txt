cmake_minimum_required(VERSION 3.21)
set(CMAKE_OSX_DEPLOYMENT_TARGET 11.0 CACHE STRING "")
set(CMAKE_CXX_STANDARD 17)

project(if20-auv2 VERSION ${IF20_VERSION} LANGUAGES C CXX OBJC OBJCXX)

foreach(v IF20_CLAP CLAP_WRAPPER_ROOT CLAP_SDK_ROOT AUDIOUNIT_SDK_ROOT)
    if(NOT DEFINED ${v})
        message(FATAL_ERROR "if20-auv2: ${v} is not set")
    endif()
endforeach()

add_subdirectory(${CLAP_WRAPPER_ROOT} clap-wrapper EXCLUDE_FROM_ALL)

add_library(if20-auv2 MODULE)
target_add_auv2_wrapper(
    TARGET if20-auv2
    OUTPUT_NAME "IF-20 test"
    BUNDLE_IDENTIFIER "com.idlefoundry.if-20-test.component"
    BUNDLE_VERSION "${IF20_VERSION}"
    MANUFACTURER_NAME "Idle Foundry"
    MANUFACTURER_CODE "IdlF"
    SUBTYPE_CODE "IF20"
    INSTRUMENT_TYPE "aumu"
    MACOS_EMBEDDED_CLAP_LOCATION "${IF20_CLAP}"
)
