cmake_minimum_required(VERSION 3.20)

project(lheadphone-ui VERSION 0.1.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

find_package(Qt6 REQUIRED COMPONENTS Widgets Qml Quick)
find_package(KF6DBusAddons REQUIRED)
find_package(KF6WindowSystem REQUIRED)

add_executable(lheadphone-ui gui/main.cpp)
target_link_libraries(lheadphone-ui
    PRIVATE
        Qt6::Widgets
        Qt6::Qml
        Qt6::Quick
        KF6::DBusAddons
        KF6::WindowSystem
)

install(TARGETS lheadphone-ui RUNTIME DESTINATION bin)
