// Liga a interface aos comandos em Rust.
(() => {
  const { invoke } = window.__TAURI__.core, { listen } = window.__TAURI__.event;
  const on = (event) => (fn) => listen(event, () => fn());
  window.api = {
    state: (state, height) => invoke('set_state', { state, height }),
    dragStart: () => invoke('drag_start'), dragEnd: () => invoke('drag_end'), resetPos: () => invoke('reset_pos'),
    menu: () => invoke('context_menu'), quit: () => invoke('quit'),
    data: (view) => invoke('data', { view }), cached: (view) => invoke('cached', { view }),
    repos: () => invoke('repos'), langs: () => invoke('langs'), compare: (friend) => invoke('compare', { friend }),
    saveImage: (dataUrl, name) => invoke('save_image', { dataUrl, name }),
    openUrl: (url) => invoke('open_url', { url }), openRepo: () => invoke('open_repo'),
    login: (user, email) => invoke('login', { user, email }), logout: () => invoke('logout'),
    getSettings: () => invoke('get_settings'), setSetting: (key, value) => invoke('set_setting', { key, value }),
    notifList: () => invoke('notif_list'), notifRead: (id) => invoke('notif_read', { id }),
    notifDelete: (id) => invoke('notif_delete', { id }), notifClear: () => invoke('notif_clear'),
    notifCheck: () => invoke('notif_check'), notifRepos: () => invoke('notif_repos'),
    notifPrefsGet: () => invoke('notif_prefs_get'), notifPrefsSet: (patch) => invoke('notif_prefs_set', { patch }),
    tokenSet: (token) => invoke('token_set', { token }), tokenClear: () => invoke('token_clear'),
    onOpenSettings: on('openSettings'), onNotifChanged: on('notif:changed'), onSettingsChanged: on('settingsChanged'),
    onWake: on('wake'), onAskUser: on('askUser'),
  };
})();
