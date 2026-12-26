" Kuarsa's private host protocol. No user startup files or plugins are sourced.
let s:dir = $KUARSA_SESSION . '/'
let s:events = s:dir . 'events'
set nomodeline noexrc noloadplugins nofixendofline hidden
set encoding=utf-8 backspace=indent,eol,start autoindent
set showcmd showmode ruler number laststatus=1
set mouse=a ttymouse=sgr ttimeout ttimeoutlen=35 timeoutlen=1400
set t_RV= t_u7= shortmess+=I
set background=light
highlight Normal ctermfg=NONE ctermbg=NONE
highlight LineNr ctermfg=67
highlight Visual ctermbg=153 ctermfg=17
highlight Search ctermbg=117 ctermfg=17
highlight StatusLine cterm=bold ctermbg=153 ctermfg=17

function! s:emit(action) abort
  call writefile([json_encode([a:action, expand('%:p'), line('.'), col('.')])], s:events, 'a')
endfunction

function! s:baseline() abort
  if &buftype ==# '' && filereadable(expand('%:p'))
    let b:kuarsa_file = expand('%:p')
    let b:kuarsa_real = resolve(b:kuarsa_file)
    let b:kuarsa_base = readfile(b:kuarsa_file, 'b')
  endif
endfunction

function! s:save(path) abort
  if !&modified
    return
  endif
  if &buftype !=# '' || resolve(expand('%:p')) !=# resolve(a:path) || !exists('b:kuarsa_base')
    throw 'Use :write to save this Vim buffer before switching notes.'
  endif
  if !filereadable(a:path) || getftype(a:path) ==# 'link' || resolve(a:path) !=# b:kuarsa_real || readfile(a:path, 'b') !=# b:kuarsa_base
    throw 'Changed on disk. Save a copy to keep your Vim edits.'
  endif
  silent update
endfunction

function! s:request(timer) abort
  let file = s:dir . 'request'
  if !filereadable(file)
    return
  endif
  let req = json_decode(readfile(file)[0])
  call delete(file)
  let reply = {'id': req.id, 'error': '', 'text': ''}
  try
    if req.op ==# 'copy'
      let eol = &fileformat ==# 'dos' ? "\r\n" : "\n"
      let reply.text = join(getline(1, '$'), eol) . (&endofline ? eol : '')
    elseif req.op ==# 'open'
      if resolve(expand('%:p')) !=# resolve(req.path)
        execute 'edit ' . fnameescape(req.path)
      endif
      if req.line > 0
        call cursor(req.line, req.column)
        normal! zv
      endif
      redraw!
    else
      if req.op !=# 'ready'
        call s:save(req.path)
      endif
      if req.op ==# 'finish' && !empty(getbufinfo({'bufmodified': 1}))
        throw 'Other Vim buffers have unsaved changes. Use :wall or return to Vim.'
      endif
    endif
  catch
    let reply.error = v:exception
  endtry
  call writefile([json_encode(reply)], s:dir . 'reply.tmp')
  call rename(s:dir . 'reply.tmp', s:dir . 'reply')
endfunction

augroup kuarsa_host
  autocmd!
  autocmd BufReadPost,BufWritePost * call s:baseline()
  autocmd BufWritePost * call s:emit('written')
  autocmd BufEnter * call s:emit('buffer')
  autocmd TextChanged,TextChangedI,TextChangedP * call s:emit('changed')
augroup END
" Keep normal gf outside a wiki target.
function! s:goto() abort
  let start = 0
  while 1
    let [target, left, right] = matchstrpos(getline('.'), '\[\[.\{-}\]\]', start)
    if left < 0
      normal! gf
      return
    endif
    if col('.') - 1 >= left && col('.') - 1 < right
      call s:emit('follow:' . strpart(target, 2, strlen(target) - 4))
      return
    endif
    let start = right
  endwhile
endfunction
nnoremap <silent> gf <Cmd>call <SID>goto()<CR>
call s:baseline()
call timer_start(30, function('s:request'), {'repeat': -1})
