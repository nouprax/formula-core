# The Win32 sample (app), its host (a tiny Markdown renderer) and its tests.
#   cmake -S samples/windows -B build/windows
#   cmake --build build/windows --config Release
#   build/windows/Release/tests.exe
cmake_minimum_required(VERSION 3.20)
project(formula_core_samples LANGUAGES CXX)

add_subdirectory(../../platforms/windows formula_core)

if(MSVC)
    add_compile_options(/W4 /WX /utf-8 /permissive-)
endif()
add_compile_definitions(UNICODE _UNICODE NOMINMAX _CRT_SECURE_NO_WARNINGS SAMPLE_DIR="${CMAKE_CURRENT_SOURCE_DIR}")

add_library(host STATIC host/host.cpp)
target_link_libraries(host PUBLIC formula_core)

add_executable(sample WIN32 app/main.cpp)
target_link_libraries(sample PRIVATE host)

add_executable(tests tests/support.cpp tests/geometry.cpp tests/snapshot.cpp)
target_link_libraries(tests PRIVATE host windowscodecs ole32)

foreach(target sample tests)
    add_custom_command(TARGET ${target} POST_BUILD
        COMMAND ${CMAKE_COMMAND} -E copy_if_different "${FORMULA_CORE_DLL}" "$<TARGET_FILE_DIR:${target}>")
endforeach()
