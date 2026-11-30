# formula-core for Windows: the header (include/formula_core.hpp) over the
# C ABI. Build the Rust library first:
#   cargo build -p formula-core-ffi --release
# then add_subdirectory() this folder and link `formula_core`. The DLL
# (FORMULA_CORE_DLL) goes next to your executable.
cmake_minimum_required(VERSION 3.20)
project(formula_core_windows LANGUAGES CXX)

get_filename_component(FORMULA_CORE_ROOT "${CMAKE_CURRENT_LIST_DIR}/../.." ABSOLUTE)
set(FORMULA_CORE_PROFILE "release" CACHE STRING "Cargo profile directory of the Rust library (release or debug)")
set(FORMULA_CORE_LIB "${FORMULA_CORE_ROOT}/target/${FORMULA_CORE_PROFILE}/formula_core_ffi.dll.lib"
    CACHE FILEPATH "Import library of formula_core_ffi.dll")
set(FORMULA_CORE_DLL "${FORMULA_CORE_ROOT}/target/${FORMULA_CORE_PROFILE}/formula_core_ffi.dll"
    CACHE FILEPATH "formula_core_ffi.dll")

add_library(formula_core INTERFACE)
target_include_directories(formula_core INTERFACE
    "${CMAKE_CURRENT_LIST_DIR}/include"
    "${FORMULA_CORE_ROOT}/crates/formula-core-ffi/include")
target_link_libraries(formula_core INTERFACE "${FORMULA_CORE_LIB}" d2d1 dwrite)
target_compile_features(formula_core INTERFACE cxx_std_17)
