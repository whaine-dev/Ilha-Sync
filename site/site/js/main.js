// O botão já baixa o arquivo do Release mais recente; aqui só mostramos a versão.
fetch('https://api.github.com/repos/whaine-dev/Ilha-Sync/releases/latest')
  .then(r => r.ok ? r.json() : Promise.reject())
  .then(rel => { document.getElementById('version').textContent = `Versão ${rel.tag_name} · Gratuito e de código aberto · Windows 10 e 11`; })
  .catch(() => {});
