#requires -Version 7.4
# Only the fixed GitHub API receives credentials. Asset redirects use a fresh unauthenticated request.
function Get-ReleaseToken {
    if ($env:GH_TOKEN) {return $env:GH_TOKEN}
    $prior=$env:GIT_TERMINAL_PROMPT
    try {
        $env:GIT_TERMINAL_PROMPT='0'
        $response="protocol=https`nhost=github.com`npath=HaiyueStudio/Servant-Plugins.git`n`n" |
            & git -c credential.interactive=false credential fill 2>$null
        $secret=($response|Where-Object {$_.StartsWith('password=')}|Select-Object -First 1)
        if (!$secret) {throw '请先用 Git 登录有权读取 Servant-Plugins 的 GitHub 账号'}
        return $secret.Substring(9)
    } finally {$env:GIT_TERMINAL_PROMPT=$prior}
}
function Read-GitHub([string]$route,[long]$max,[string]$destination='') {
    if ($route -cnotmatch '^(latest|tags/plugins-v[0-9]+\.[0-9]+\.[0-9]+|assets/[0-9]+)$') {throw 'Invalid GitHub release path'}
    $handler=[Net.Http.HttpClientHandler]::new()
    $handler.AllowAutoRedirect=$false
    $handler.UseCookies=$false
    $client=[Net.Http.HttpClient]::new($handler)
    $uri=[uri]("https://api.github.com/repos/HaiyueStudio/Servant-Plugins/releases/"+$route)
    $cancel=[Threading.CancellationTokenSource]::new([timespan]::FromSeconds(900))
    try {
        for ($i=0;$i -lt 2;$i++) {
            $req=[Net.Http.HttpRequestMessage]::new('GET',$uri)
            $req.Headers.UserAgent.ParseAdd('Servant-Plugins/1')
            if (!$i) {
                $req.Headers.Authorization=[Net.Http.Headers.AuthenticationHeaderValue]::new('Bearer',(Get-ReleaseToken))
                if ($route.StartsWith('assets/')) {$req.Headers.Accept.ParseAdd('application/octet-stream')}
            }
            $res=$null
            try {
                $res=$client.Send($req,[Net.Http.HttpCompletionOption]::ResponseHeadersRead,$cancel.Token)
                if (!$i -and $route.StartsWith('assets/') -and [int]$res.StatusCode -in 302,307) {
                    $uri=$res.Headers.Location
                    if (!$uri.IsAbsoluteUri -or $uri.Scheme -ne 'https' -or !$uri.IsDefaultPort -or $uri.UserInfo -or
                        $uri.Host -notin 'release-assets.githubusercontent.com','objects.githubusercontent.com') {throw '拒绝下载地址'}
                    continue
                }
                if ([int]$res.StatusCode -ne 200 -or $res.Content.Headers.ContentLength -gt $max) {throw "GitHub 下载失败 HTTP $([int]$res.StatusCode)"}
                $dst=if ($destination) {[IO.File]::Open($destination,'CreateNew','Write','None')} else {[IO.MemoryStream]::new()}
                try {
                    $stream=$res.Content.ReadAsStream()
                    $buf=[byte[]]::new(65536)
                    while (($n=$stream.ReadAsync($buf,0,$buf.Length,$cancel.Token).GetAwaiter().GetResult()) -gt 0) {
                        if ($dst.Length+$n -gt $max) {throw 'Release exceeds size limit'}
                        $dst.Write($buf,0,$n)
                    }
                    if (!$destination) {return [Text.Encoding]::UTF8.GetString($dst.ToArray())|ConvertFrom-Json -AsHashtable -Depth 16}
                    return
                } finally {$dst.Dispose()}
            } finally {if ($res) {$res.Dispose()};$req.Dispose()}
        }
    } finally {$client.Dispose();$cancel.Dispose()}
}
function Confirm-Release($envelope,[long]$floor=0) {
    $data=[Convert]::FromBase64String($envelope.payload)
    $rsa=[Security.Cryptography.RSA]::Create()
    try {
        $key=[Convert]::FromBase64String('MIIBojANBgkqhkiG9w0BAQEFAAOCAY8AMIIBigKCAYEAnlXf483yto1Zuvvbil+dNErT5sU5Q7vQfYflAOW5hiJQ5sn1wb2fGt28KRwJrkn5Geum2RufAm1hBWnsgCcPxkxbih/WnnbutXYpSTeacjBZoU2yv5OY2UKE0JHuN8UPpSXcj83d8SZDeb6GQyZQCfB7u/NrB7+XL3uLYlwT1F7ecrvYBFlCpzemTVTtfwd+heXOrDGtzMNza6df4hErfvD0Oc1b1U80lD64L5AS09dsuqwvnn5cb0BBAeA96wspL34ESqv3hPqR/EucZHChbx916B9pK+Ef6RDuoUdnyI81JjOtHeBPyiCvaehVTVmeqKZw8YoqJ+VGy6FeHvjrz2Wr/XWvEET2XO84tlrOJwmZOV0XhamX5lnmHOkUV21ZFbHkvQk5MkyA1r0NqTs8RsWJ2SayeGVyAS2rdfm8qGI27oxT1gkARBXcmDIFFJjsYRf7dR0KQnv+YMdxlcfzBb51GN430fl94aaclPbbR/wh4ki6xdRQhTbZBAnhNG0dAgMBAAE=')
        $consumed=0
        $rsa.ImportSubjectPublicKeyInfo($key,[ref]$consumed)
        if (!$rsa.VerifyData($data,[Convert]::FromBase64String($envelope.signature),'SHA256',[Security.Cryptography.RSASignaturePadding]::Pss)) {throw '发行签名无效'}
    } finally {$rsa.Dispose()}
    $record=[Text.Encoding]::UTF8.GetString($data)|ConvertFrom-Json -AsHashtable -Depth 16
    if ($record.repository -cne 'HaiyueStudio/Servant-Plugins' -or $record.format -ne 1 -or $record.tag -cnotmatch '^plugins-v\d+\.\d+\.\d+$' -or
        $record.sequence -lt 1 -or $record.sequence -lt $floor -or $record.plugins.Count -notin (1..256)) {throw '拒绝旧版或不兼容的发行目录'}
    if ([datetimeoffset]$record.expires -le [datetimeoffset]::UtcNow){throw '发行签名已过期'}
    $ids=@{}
    foreach ($p in $record.plugins) {
        if ($p.id -cnotmatch '^[a-z0-9.-]+$' -or $p.version -cnotmatch '^\d+\.\d+\.\d+$' -or
            $p.file -cne "$($p.id)-$($p.version).zip" -or $p.sha256 -cnotmatch '^[a-f0-9]{64}$' -or
            $p.asset -lt 1 -or $p.bytes -lt 1 -or $p.bytes -gt 256MB) {throw '非法发行包'}
        $ids.Add($p.id,$true)
    }
    return $record
}
function Get-SignedRelease([string]$tag) {
    $route=if ($tag) {"tags/$tag"} else {'latest'}
    $r=Read-GitHub $route 2MB
    $assets=@($r.assets|Where-Object name -CEQ 'signed.json')
    if ($assets.Count -ne 1 -or $r.draft -or $r.prerelease) {throw '未找到正式签名目录'}
    $envlp=Read-GitHub "assets/$($assets[0].id)" 1MB
    $c=Confirm-Release $envlp
    if ($c.tag -cne $r.tag_name -or ($tag -and $tag -cne $c.tag)) {throw '发行标签不匹配'}
    return $envlp
}
function Save-SignedAsset($p,[string]$destination) {
    Read-GitHub "assets/$($p.asset)" $p.bytes $destination
    if ((Get-Item -LiteralPath $destination).Length -ne $p.bytes -or (Get-FileHash -LiteralPath $destination).Hash -ne $p.sha256) {throw '发行包摘要不匹配'}
}
