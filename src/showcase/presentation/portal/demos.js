(function(){var f=document.getElementById('player'),bs=[].slice.call(document.querySelectorAll('.dt-item[data-src]')),t=document.getElementById('dp-title'),sm=document.getElementById('dp-sum');
function pick(key,scroll){var b=bs.filter(function(x){return x.dataset.key===key})[0]||bs[0];if(!b)return;bs.forEach(function(x){x.setAttribute('aria-pressed',x===b)});
const same=f.getAttribute('src')===b.dataset.src;if(!same)f.setAttribute('src',b.dataset.src);if(scroll){const go=()=>{try{f.focus();f.contentWindow.postMessage({sdhPlay:1},'*')}catch(e){}};if(same)go();else f.addEventListener('load',go,{once:true});}for(let p=b.parentElement;p;p=p.parentElement)if(p.tagName==='DETAILS')p.open=true;const dd=b.querySelector('.dt-d');t.textContent=b.querySelector('.dt-t').textContent+(dd?'（'+dd.textContent+'）':'');sm.innerHTML=b.querySelector('.dt-s').innerHTML;
if(location.hash.slice(1)!==b.dataset.key)history.replaceState(null,'','#'+b.dataset.key);if(scroll)f.scrollIntoView({behavior:'smooth',block:'start'})}
bs.forEach(function(b){b.onclick=function(){pick(b.dataset.key,true)}});
[].forEach.call(document.querySelectorAll('[data-go]'),function(a){a.onclick=function(e){e.preventDefault();pick(a.dataset.go,true)}});
window.addEventListener('message',function(e){var d=e.data;if(d&&d.sdhDemo){pick(String(d.sdhDemo).replace(/\.html$/,''),false)}});
window.addEventListener('hashchange',function(){pick(location.hash.slice(1),false)});
pick(decodeURIComponent(location.hash.slice(1)),false);})();