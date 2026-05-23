cmake_minimum_required(VERSION 3.20)
project(CodebaseSnapshot VERSION 3.0 LANGUAGES C CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_C_STANDARD 11)

include(FetchContent)
set(FETCHCONTENT_QUIET OFF)

# Suppress FetchContent_Populate deprecation warning on CMake 3.30+
if(POLICY CMP0169)
    cmake_policy(SET CMP0169 OLD)
endif()

# ── OpenGL (system) ───────────────────────────────────────────────────────────
find_package(OpenGL REQUIRED)

# ── GLFW ─────────────────────────────────────────────────────────────────────
FetchContent_Declare(glfw
    GIT_REPOSITORY https://github.com/glfw/glfw.git
    GIT_TAG        3.4
    GIT_SHALLOW    TRUE)
set(GLFW_BUILD_DOCS     OFF CACHE BOOL "" FORCE)
set(GLFW_BUILD_TESTS    OFF CACHE BOOL "" FORCE)
set(GLFW_BUILD_EXAMPLES OFF CACHE BOOL "" FORCE)
FetchContent_MakeAvailable(glfw)

# ── Dear ImGui ────────────────────────────────────────────────────────────────
FetchContent_Declare(imgui
    GIT_REPOSITORY https://github.com/ocornut/imgui.git
    GIT_TAG        v1.91.6
    GIT_SHALLOW    TRUE)
FetchContent_MakeAvailable(imgui)

add_library(imgui_lib STATIC
    ${imgui_SOURCE_DIR}/imgui.cpp
    ${imgui_SOURCE_DIR}/imgui_draw.cpp
    ${imgui_SOURCE_DIR}/imgui_tables.cpp
    ${imgui_SOURCE_DIR}/imgui_widgets.cpp
    ${imgui_SOURCE_DIR}/backends/imgui_impl_glfw.cpp
    ${imgui_SOURCE_DIR}/backends/imgui_impl_opengl3.cpp)
target_include_directories(imgui_lib PUBLIC
    ${imgui_SOURCE_DIR}
    ${imgui_SOURCE_DIR}/backends)
target_link_libraries(imgui_lib PUBLIC glfw OpenGL::GL)
if(APPLE)
    target_link_libraries(imgui_lib PUBLIC
        "-framework Cocoa" "-framework IOKit" "-framework CoreVideo")
endif()

# ── tree-sitter core ──────────────────────────────────────────────────────────
FetchContent_Declare(tree_sitter
    GIT_REPOSITORY https://github.com/tree-sitter/tree-sitter.git
    GIT_TAG        v0.24.4
    GIT_SHALLOW    TRUE)
FetchContent_GetProperties(tree_sitter)
if(NOT tree_sitter_POPULATED)
    FetchContent_Populate(tree_sitter)
endif()

add_library(tree_sitter_lib STATIC
    ${tree_sitter_SOURCE_DIR}/lib/src/lib.c)
target_include_directories(tree_sitter_lib PUBLIC
    ${tree_sitter_SOURCE_DIR}/lib/include)

# ─────────────────────────────────────────────────────────────────────────────
# KEY FIX: add_ts_grammar uses FetchContent_Populate (NOT MakeAvailable).
#
# FetchContent_MakeAvailable calls add_subdirectory() on the downloaded repo,
# which processes the grammar's own CMakeLists.txt. Every grammar defines an
# add_custom_target(ts-test ...) which causes a fatal duplicate-target error
# when more than one grammar is included.
#
# FetchContent_Populate only downloads the source; it never calls
# add_subdirectory(), so the grammar's CMakeLists.txt is never read and the
# conflicting ts-test targets are never created.
#
# Usage:
#   ts_grammar_add(NAME <name> REPO <url> TAG <tag>)
#   ts_grammar_add(NAME <name> REPO <url> TAG <tag> SUBDIR <relative/src/dir>)
# ─────────────────────────────────────────────────────────────────────────────
function(ts_grammar_add)
    cmake_parse_arguments(_G "" "NAME;REPO;TAG;SUBDIR" "" ${ARGN})
    if(NOT _G_SUBDIR)
        set(_G_SUBDIR "src")
    endif()

    FetchContent_Declare(ts_${_G_NAME}
        GIT_REPOSITORY ${_G_REPO}
        GIT_TAG        ${_G_TAG}
        GIT_SHALLOW    TRUE)

    FetchContent_GetProperties(ts_${_G_NAME})
    if(NOT ts_${_G_NAME}_POPULATED)
        FetchContent_Populate(ts_${_G_NAME})
    endif()

    set(_PDIR "${ts_${_G_NAME}_SOURCE_DIR}/${_G_SUBDIR}")
    set(_SRCS "${_PDIR}/parser.c")

    if(EXISTS "${_PDIR}/scanner.c")
        list(APPEND _SRCS "${_PDIR}/scanner.c")
    elseif(EXISTS "${_PDIR}/scanner.cc")
        list(APPEND _SRCS "${_PDIR}/scanner.cc")
        set_source_files_properties("${_PDIR}/scanner.cc"
            PROPERTIES LANGUAGE CXX)
    endif()

    add_library(ts_grammar_${_G_NAME} STATIC ${_SRCS})
    target_include_directories(ts_grammar_${_G_NAME} PRIVATE "${_PDIR}")
    target_link_libraries(ts_grammar_${_G_NAME} PUBLIC tree_sitter_lib)
endfunction()

# ── Language grammars (all use Populate-only, no add_subdirectory) ────────────
ts_grammar_add(NAME python
    REPO https://github.com/tree-sitter/tree-sitter-python
    TAG  v0.23.6)

ts_grammar_add(NAME javascript
    REPO https://github.com/tree-sitter/tree-sitter-javascript
    TAG  v0.23.1)

ts_grammar_add(NAME c
    REPO https://github.com/tree-sitter/tree-sitter-c
    TAG  v0.23.4)

ts_grammar_add(NAME cpp
    REPO https://github.com/tree-sitter/tree-sitter-cpp
    TAG  v0.23.4)

ts_grammar_add(NAME go
    REPO https://github.com/tree-sitter/tree-sitter-go
    TAG  v0.23.4)

ts_grammar_add(NAME rust
    REPO https://github.com/tree-sitter/tree-sitter-rust
    TAG  v0.23.2)

ts_grammar_add(NAME java
    REPO https://github.com/tree-sitter/tree-sitter-java
    TAG  v0.23.5)

ts_grammar_add(NAME csharp
    REPO https://github.com/tree-sitter/tree-sitter-c-sharp
    TAG  v0.23.1)

ts_grammar_add(NAME css
    REPO https://github.com/tree-sitter/tree-sitter-css
    TAG  v0.23.2)

ts_grammar_add(NAME html
    REPO https://github.com/tree-sitter/tree-sitter-html
    TAG  v0.23.2)

ts_grammar_add(NAME bash
    REPO https://github.com/tree-sitter/tree-sitter-bash
    TAG  v0.23.3)

ts_grammar_add(NAME ruby
    REPO https://github.com/tree-sitter/tree-sitter-ruby
    TAG  v0.23.1)

# PHP lives in a php/ subdirectory within the repo
ts_grammar_add(NAME php
    REPO    https://github.com/tree-sitter/tree-sitter-php
    TAG     v0.23.11
    SUBDIR  php/src)

# TypeScript repo contains two parsers (typescript + tsx) in subdirectories.
# We download once and define two grammar targets manually.
FetchContent_Declare(ts_typescript_repo
    GIT_REPOSITORY https://github.com/tree-sitter/tree-sitter-typescript
    GIT_TAG        v0.23.2
    GIT_SHALLOW    TRUE)

FetchContent_GetProperties(ts_typescript_repo)
if(NOT ts_typescript_repo_POPULATED)
    FetchContent_Populate(ts_typescript_repo)
endif()

add_library(ts_grammar_typescript STATIC
    ${ts_typescript_repo_SOURCE_DIR}/typescript/src/parser.c
    ${ts_typescript_repo_SOURCE_DIR}/typescript/src/scanner.c)
target_include_directories(ts_grammar_typescript PRIVATE
    ${ts_typescript_repo_SOURCE_DIR}/typescript/src)
target_link_libraries(ts_grammar_typescript PUBLIC tree_sitter_lib)

add_library(ts_grammar_tsx STATIC
    ${ts_typescript_repo_SOURCE_DIR}/tsx/src/parser.c
    ${ts_typescript_repo_SOURCE_DIR}/tsx/src/scanner.c)
target_include_directories(ts_grammar_tsx PRIVATE
    ${ts_typescript_repo_SOURCE_DIR}/tsx/src)
target_link_libraries(ts_grammar_tsx PUBLIC tree_sitter_lib)

# ── Main executable ───────────────────────────────────────────────────────────
add_executable(snapshot
    main.cpp
    src/app.cpp
    src/file_tree.cpp
    src/comment_remover.cpp
    src/snapshot.cpp)

target_include_directories(snapshot PRIVATE src)

target_link_libraries(snapshot PRIVATE
    imgui_lib
    tree_sitter_lib
    ts_grammar_python
    ts_grammar_javascript
    ts_grammar_typescript
    ts_grammar_tsx
    ts_grammar_c
    ts_grammar_cpp
    ts_grammar_go
    ts_grammar_rust
    ts_grammar_java
    ts_grammar_csharp
    ts_grammar_css
    ts_grammar_html
    ts_grammar_bash
    ts_grammar_ruby
    ts_grammar_php)

if(MSVC)
    target_compile_options(snapshot PRIVATE /W3 /O2 /utf-8)
    target_compile_definitions(snapshot PRIVATE
        _CRT_SECURE_NO_WARNINGS NOMINMAX WIN32_LEAN_AND_MEAN)
else()
    target_compile_options(snapshot PRIVATE -Wall -Wextra -O2)
endif()

# On MinGW, link against required Windows system libraries for OpenGL + GLFW
if(MINGW)
    target_link_libraries(snapshot PRIVATE opengl32 gdi32 user32 shell32)
endif()

# Copy the binary to the project root after a successful build
add_custom_command(TARGET snapshot POST_BUILD
    COMMAND ${CMAKE_COMMAND} -E copy
        $<TARGET_FILE:snapshot>
        ${CMAKE_SOURCE_DIR}/snapshot$<$<PLATFORM_ID:Windows>:.exe>)