#pragma once

#include "App.xaml.g.h"

namespace winrt::Sample::implementation {

struct App : AppT<App> {
    App();
    void OnLaunched(Microsoft::UI::Xaml::LaunchActivatedEventArgs const &);

  private:
    Microsoft::UI::Xaml::Window window{nullptr};
};

} // namespace winrt::Sample::implementation
