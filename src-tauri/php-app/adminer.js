/**
 * Adminer Desktop — AI 自动驾驶舱驱动插件 v4
 *
 * 核心设计哲学：Adminer = URL 状态机，一切操作都是 URL 参数拼接。
 *
 * 关键设计理念 —— 用户视角输出：
 *   扫描结果不是原始 URL 参数，而是经过语义转换的"用户可读描述"。
 *   AI 直接阅读扫描结果即可用自然语言向用户汇报，无需翻译技术细节。
 *
 * 三个全局函数：
 *   1. __AI_GET_CONTEXT__    — 解析当前 URL，获取状态（含用户描述）
 *   2. __AI_SCAN_ELEMENTS__  — 扫描页面，返回用户视角的能力地图 + 数据
 *   3. __AI_DRIVER__         — URL 导航引擎（NAVIGATE / SUBMIT_FORM）
 */
// ── 淡色主题检查（立即执行，防止FOUC） ──
(function() {
    try {
        if (window.__LIGHT_THEME__ === true) {
            // 立即设置背景色，防止闪烁
            document.documentElement.style.setProperty('color-scheme', 'light');
            document.documentElement.style.backgroundColor = '#ffffff';
            document.body.style.backgroundColor = '#ffffff';
            document.body.classList.add('light-theme');
            
            // 添加内联样式覆盖
            var style = document.getElementById('__light_theme_override__');
            if (!style) {
                style = document.createElement('style');
                style.id = '__light_theme_override__';
                style.textContent = 'html, body { background: #ffffff !important; } * { background-image: none !important; }';
                document.head.insertBefore(style, document.head.firstChild);
            }
            
            if (!document.getElementById('light-theme-css')) {
                var l = document.createElement('link');
                l.id = 'light-theme-css';
                l.rel = 'stylesheet';
                l.href = 'adminer-light.css';
                document.head.appendChild(l);
            }
        }
    } catch(e) {}
})();

// ── 守卫必须在 IIFE 之外 ──

    // ─────────────────────────────────────────────
    // 自动登录 — 当页面是登录页但URL有认证参数时自动提交
    // ─────────────────────────────────────────────
    function __AI_AUTO_LOGIN__() {
        try {
            var urlParams = new URL(window.location.href).searchParams;
            var server = urlParams.get('server');
            var username = urlParams.get('username');
            var db = urlParams.get('db');
            
            // 只在URL有认证参数但页面显示登录表单时才自动登录
            // 避免在import/export等页面误提交登录
            if (!server || !username) return;
            
            // 检查是否有登录表单
            var forms = document.querySelectorAll('form');
            for (var i = 0; i < forms.length; i++) {
                var form = forms[i];
                var inputs = form.querySelectorAll('input[name]');
                var hasServer = false, hasUsername = false, hasPassword = false, hasDb = false;
                inputs.forEach(function(el) {
                    var name = el.name || '';
                    if (name.indexOf('auth[server]') === 0) hasServer = true;
                    if (name.indexOf('auth[username]') === 0) hasUsername = true;
                    if (name.indexOf('auth[password]') === 0) hasPassword = true;
                    if (name.indexOf('auth[db]') === 0) hasDb = true;
                });
                if (hasServer && hasUsername && hasPassword && hasDb) {
                    // 找到登录表单，自动填充并提交
                    inputs.forEach(function(el) {
                        var name = el.name || '';
                        if (name === 'auth[server]') el.value = server || 'localhost';
                        else if (name === 'auth[username]') el.value = username || 'root';
                        else if (name === 'auth[password]') el.value = urlParams.get('password') || '123456';
                        else if (name === 'auth[db]') el.value = db || '';
                    });
                    form.submit();
                    return;
                }
            }
        } catch(e) {}
    }

if (!window.__AI_PROXY_INITIALIZED__) {

    // ─────────────────────────────────────────────
    // 辅助：将技术描述转换为用户可读的 UI 描述
    // ─────────────────────────────────────────────
    function describeTablePage(db, table) {
        if (table) return '「' + db + '」数据库中的「' + table + '」表 — 显示表结构和数据，可进行增删改查';
        return '「' + db + '」数据库概览页 — 显示所有数据表列表';
    }
    function isChinesePage(desc) {
        return desc.indexOf('表') >= 0 || desc.indexOf('数据库') >= 0 || desc.indexOf('概览') >= 0 || desc.indexOf('导入') >= 0 || desc.indexOf('导出') >= 0;
    }
    function describeSqlPage(db) {
        return 'SQL 执行器页面 — 可输入任意 SQL 语句查询数据库「' + db + '」';
    }
    function describeEditPage(db, table) {
        return '正在编辑「' + db + '」数据库中「' + table + '」表的某条记录';
    }
    function describeCreatePage(db) {
        return '创建新表向导页 — 可为数据库「' + db + '」新建表结构';
    }
    function describeImportPage(db) {
        return '数据导入页 — 可从 CSV/SQL 文件向数据库「' + db + '」导入数据';
    }
    function describeExportPage(db, table) {
        if (table) return '数据导出页 — 可将「' + db + '」数据库中的「' + table + '」表导出为多种格式';
        return '数据导出页 — 可导出数据库「' + db + '」的全部或部分内容';
    }

    function getPageDescription(ctx) {
        var title = ctx.page_title || '';
        if (title.indexOf('登录') >= 0) return 'Adminer 登录页 — 需要输入数据库服务器信息登录';
        if (ctx.is_login_page) return 'Adminer 登录页 — 请先登录后再操作';
        if (ctx.is_sql_page) return describeSqlPage(ctx.db);
        if (ctx.is_edit_page) return describeEditPage(ctx.db, ctx.edit_table);
        if (ctx.is_create_page) return describeCreatePage(ctx.db);
        if (ctx.is_import_page) return describeImportPage(ctx.db);
        if (ctx.is_dump_page) return describeExportPage(ctx.db, ctx.table);
        if (ctx.table) return describeTablePage(ctx.db, ctx.table);
        if (ctx.db) return describeTablePage(ctx.db, null);
        return 'Adminer 数据库管理工具';
    }

    function describeTableRow(row, columns) {
        if (!row.raw_values || row.raw_values.length === 0) return '(空行)';
        // 如果有行内操作，标注可操作
        var actionHint = '';
        if (row.row_inline_actions.length > 0) {
            var acts = row.row_inline_actions.map(function(a) { return a.label; });
            actionHint = ' [可: ' + acts.join(' / ') + ']';
        }
        if (row.row_selector) actionHint += ' [可勾选]';
        return row.display_summary + actionHint;
    }

    function describeForm(form, index) {
        var purpose = '通用表单';
        var specs = form.param_specs || [];
        var names = specs.map(function(s) { return s.name; }).filter(Boolean);

        if (names.some(function(n) { return n.indexOf('auth[') === 0; })) purpose = '数据库连接登录表单';
        else if (names.indexOf('query') >= 0) purpose = 'SQL 查询执行表单';
        else if (names.indexOf('lang') >= 0) purpose = '界面语言切换表单';
        else if (names.indexOf('logout') >= 0) purpose = '退出登录表单';
        else if (names.some(function(n) { return n.indexOf('where[') === 0 || n.indexOf('columns[') === 0; })) purpose = '数据筛选搜索表单（必须同时填写columns[N][col]和where[N][col]才能生效）';
        else if (names.some(function(n) { return n.indexOf('fields[') === 0; })) purpose = '数据编辑保存表单';

        return purpose;
    }

    // ─────────────────────────────────────────────
    // 1. 环境感知 — 解析 URL，返回用户视角的状态
    // ─────────────────────────────────────────────
    window.__AI_GET_CONTEXT__ = function () {
        try {
            var fullUrl = window.location.href;
            var url = new URL(fullUrl);
            var params = url.searchParams;
            var ctx = {
                server: params.get('server') || '',
                username: params.get('username') || '',
                db: params.get('db') || '',
                ns: params.get('ns') || '',
                table: params.get('table') || params.get('select') || '',
                edit_table: params.get('edit') || '',
                where_clause: params.get('where') || '',
                sql: params.get('sql') || '',
                page_title: document.title || 'Adminer',
                is_sql_page: params.has('sql'),
                is_edit_page: params.has('edit'),
                is_import_page: params.has('import'),
                is_dump_page: params.has('dump'),
                is_create_page: params.has('create'),
                is_privileges_page: params.has('privileges'),
                is_login_page: !params.has('server')
            };
            return {
                status: "success",
                data: {
                    full_url: fullUrl,
                    // 用户视角描述
                    page_description: getPageDescription(ctx),
                    connection: ctx.server ? ctx.server + ' / ' + (ctx.db || '未选库') : '未连接',
                    current_view: ctx.table ? '正在查看表: ' + ctx.table : (ctx.db ? '数据库概览' : '登录页'),
                    // 技术参数（供 AI 拼 URL 使用）
                    server: ctx.server,
                    username: ctx.username,
                    db: ctx.db,
                    ns: ctx.ns,
                    table: ctx.table,
                    edit_table: ctx.edit_table,
                    where_clause: ctx.where_clause,
                    sql: ctx.sql,
                    page_title: ctx.page_title,
                    is_sql_page: ctx.is_sql_page,
                    is_edit_page: ctx.is_edit_page,
                    is_import_page: ctx.is_import_page,
                    is_dump_page: ctx.is_dump_page,
                    is_create_page: ctx.is_create_page,
                    is_privileges_page: ctx.is_privileges_page,
                    is_login_page: ctx.is_login_page
                }
            };
        } catch (e) {
            return { status: "error", message: e.message };
        }
    };

    // ─────────────────────────────────────────────
    // 2. 参数能力地图 — 用户视角扫描
    //
    // 核心：扫描结果每个字段都带 user_description，
    // AI 直接读 user_description 就能向用户描述界面。
    // ─────────────────────────────────────────────
    window.__AI_SCAN_ELEMENTS__ = function () {
        try {
            // 清除之前的pending导航
            if (window.__AI_PENDING_NAV__) {
                var pendingUrl = window.__AI_PENDING_NAV__;
                window.__AI_PENDING_NAV__ = null;
                window.location.href = pendingUrl;
                return {status: 'redirecting', message: '正在导航到数据页面'};
            }
            var urlParams = new URL(window.location.href).searchParams;

            // ── 维度一：导航能力（带用户描述） ──
            var navigation_actions = [];
            var allLinks = Array.from(document.querySelectorAll("a[href]"));
            allLinks.forEach(function (el) {
                var href = el.getAttribute("href") || '';
                // 处理 &amp; 编码（Adminer HTML 中常见）
                href = href.replace(/&amp;/g, '&');
                var text = (el.innerText || '').trim();
                if (!href || !href.startsWith('?')) return;

                var paramObj = {};
                try {
                    var u = new URL('http://local/' + href);
                    u.searchParams.forEach(function (v, k) { paramObj[k] = v; });
                } catch (e) { return; }

                // 生成用户视角的描述
                var userDescription = '';
                var actionType = 'GENERAL_NAVIGATION';

                if (paramObj.sql) {
                    actionType = 'SQL_EXECUTE';
                    var sqlPreview = paramObj.sql.replace(/\+/g, ' ').substring(0, 50);
                    userDescription = '执行SQL查询: ' + sqlPreview + (sqlPreview.length >= 50 ? '...' : '');
                } else if (paramObj.table || paramObj.select) {
                    actionType = 'VIEW_TABLE_DATA';
                    var t = paramObj.table || paramObj.select;
                    userDescription = '打开表「' + t + '」的数据和结构';
                    if (paramObj.order) {
                        var desc = paramObj.desc ? '（降序）' : '（升序）';
                        userDescription += '，按「' + paramObj.order + '」列' + desc + '排列';
                    }
                } else if (paramObj.edit) {
                    actionType = 'EDIT_ROW';
                    var whereInfo = paramObj.where ? '（条件: ' + paramObj.where + '）' : '';
                    userDescription = '编辑表「' + paramObj.edit + '」的指定记录' + whereInfo;
                } else if (paramObj.import) {
                    actionType = 'IMPORT_DATA';
                    userDescription = '打开数据导入向导，可从文件导入数据到当前数据库';
                } else if (paramObj.dump) {
                    actionType = 'EXPORT_DATA';
                    userDescription = '打开数据导出向导，可将表数据导出为多种格式';
                } else if (paramObj.create) {
                    actionType = 'CREATE_TABLE';
                    userDescription = '打开建表向导，可为当前数据库创建新表';
                } else if (paramObj.privileges) {
                    actionType = 'MANAGE_PRIVILEGES';
                    userDescription = '打开权限管理页面，可配置数据库用户权限';
                } else if (paramObj.lang) {
                    actionType = 'LANGUAGE_SWITCH';
                    var langNames = {zh:'中文',en:'English',fr:'Français',de:'Deutsch',es:'Español',ru:'Русский',ja:'日本語',ko:'한국어'};
                    userDescription = '将界面语言切换为: ' + (langNames[paramObj.lang] || paramObj.lang);
                } else if (paramObj.logout) {
                    actionType = 'LOGOUT';
                    userDescription = '退出当前登录';
                } else {
                    // 通用：用链接文字描述
                    userDescription = text ? '点击「' + text + '」' : '导航到相关页面';
                }

                navigation_actions.push({
                    action_type: actionType,
                    // user_description 让 AI 直接引用向用户描述
                    user_description: userDescription,
                    visual_text: text || '链接',
                    target_url: href,
                    params: paramObj
                });
            });
            // 去重：对于同一张表，如果同时有table=和select=链接，只保留select=（数据页优先）
            var dedupKeys = {};
            var nonViewActions = [];
            navigation_actions.forEach(function(na) {
                if (na.action_type === 'VIEW_TABLE_DATA') {
                    var key = na.params.table || na.params.select || na.target_url;
                    if (key) {
                        // 优先保留select=链接（数据视图），去掉table=链接（结构视图）
                        var hasSelect = !!na.params.select;
                        var existing = dedupKeys[key];
                        if (!existing || (hasSelect && !existing.params.select)) {
                            dedupKeys[key] = na;
                        }
                    } else {
                        nonViewActions.push(na);
                    }
                } else {
                    nonViewActions.push(na);
                }
            });
            navigation_actions = nonViewActions.concat(Object.values(dedupKeys));

            // ── 维度二：当前数据表（用户视角） ──
            var contextual_data_table = null;
            var maxRetries = 20;
            var retryDelay = 1000;
            var waitCount = 0;
            var lastScanResult = null;
            var tableFound = false;

            var performScan = function () {
                // 诊断信息
                var allTables = Array.from(document.querySelectorAll("table"));
                window.__AI_SCAN_DIAG__ = {
                    url: window.location.href.split('?')[0].split('/').pop(),
                    tableCount: allTables.length,
                    formsCount: document.querySelectorAll("form").length,
                    queryTextarea: document.querySelector('textarea[name="query"]') ? 'found' : 'not found'
                };
                // 优先找data table: checkable或nowrap类
                var dataTables = document.querySelectorAll("table.checkable, table.nowrap");
                if (dataTables.length === 0) dataTables = document.querySelectorAll("table");
                dataTables = Array.from(dataTables);
                // DEBUG: 记录找到的所有table

                // 区分data table和structure table
                // data table: 有checkable类或id="table"
                // structure table: 有id="label-name"或class="nowrap"（列定义表）
                var validTables = [];
                var dataTable = null;
                var structureTable = null;
                for (var ti = 0; ti < dataTables.length; ti++) {
                    var tbl = dataTables[ti];
                    var trs = tbl.querySelectorAll("tr");
                    var tbodyRows = tbl.querySelectorAll("tbody tr");
                    // data table: checkable类或id="table"
                    var isDataTable = tbl.classList.contains('checkable') || tbl.id === 'table';
                    // structure table: nowrap+odds类，无checkable，且不是SQL结果
                    var isStructureTable = tbl.classList.contains('nowrap') && 
                                           tbl.classList.contains('odds') && 
                                           !tbl.classList.contains('checkable') &&
                                           !tbl.closest('.scrollable');
                    // SQL结果table: nowrap+odds且在.scrollable内，仅在SQL页面
                    if (!isDataTable && !isStructureTable && tbl.classList.contains('nowrap') && 
                        tbl.classList.contains('odds') && tbl.closest('.scrollable') &&
                        urlParams.has('sql') && urlParams.get('sql') !== '') {
                        isDataTable = true;
                    }
                    if (isDataTable) dataTable = tbl;
                    else if (isStructureTable && !structureTable) structureTable = tbl;
                }
                // 优先级：data table > SQL结果table > structure table
                var mainTable = dataTable || structureTable;
                if (!mainTable) return null;
                // 如果dataTable存在但被structureTable覆盖，切换到dataTable
                if (dataTable && dataTable !== mainTable) {
                    mainTable = dataTable;
                }
                // 如果URL有sql参数且有SQL结果table，优先使用
                if (urlParams.has('sql') && urlParams.get('sql') !== '' && dataTable) {
                    mainTable = dataTable;
                }

                /* mainTable已在上文确定 */
                var isCheckable = mainTable.classList.contains('checkable');
                // tableType判断：SQL结果 > 数据表 > 结构表
                var hasSqlParam = urlParams.has('sql') && urlParams.get('sql') !== '';
                var hasTableParam = urlParams.has('table') && urlParams.get('table') !== '';
                var hasSelectParam = urlParams.has('select') && urlParams.get('select') !== '';
                var tableType;
                if (hasSqlParam) {
                    tableType = "sql_result";
                } else if (hasTableParam && !hasSelectParam) {
                    // URL有&table=但无&select=，这是结构表页面
                    tableType = "structure";
                } else {
                    tableType = (dataTable === mainTable ? "data" : "structure");
                }

                var tableName = urlParams.get('table') || urlParams.get('select') || '';

                var headerRow = mainTable.querySelector('thead tr') || mainTable.querySelector('tr');
                var headers = [];
                if (headerRow) {
                    headers = Array.from(headerRow.querySelectorAll("th")).map(function (th) {
                        return th.innerText.trim();
                    });
                    if (headers.length === 0) {
                        headers = Array.from(headerRow.querySelectorAll("td")).map(function (td) {
                            return td.innerText.trim();
                        });
                    }
                }

                // 优先取tbody行，其次取所有非第一行
                var dataRows = mainTable.querySelectorAll("tbody tr");
                if (dataRows.length === 0) {
                    var allTrs = Array.from(mainTable.querySelectorAll("tr"));
                    if (allTrs.length > 1) dataRows = allTrs.slice(1);
                }
                if (dataRows.length === 0) return null;

                var rows = Array.from(dataRows).map(function (row, rowIndex) {
                    var cells = Array.from(row.querySelectorAll("td"));
                    var rowActions = [];
                    var displayValues = [];

                    cells.forEach(function (cell) {
                        var text = (cell.innerText || '').trim();
                        if (text && text.length > 0) {
                            displayValues.push(text.length > 30 ? text.substring(0, 30) + '...' : text);
                        }
                        cell.querySelectorAll("a[href*='edit'], a[href*='drop']").forEach(function (link) {
                            var href = link.getAttribute('href') || '';
                            var label = href.includes('drop=') ? '删除' : '编辑';
                            if (link.innerText) label = link.innerText.trim() || label;
                            rowActions.push({ action_type: href.includes('drop=') ? 'delete' : 'edit', label: label, target_url: href });
                        });
                    });

                    var rowSelector = null;
                    var checkbox = row.querySelector("input[type='checkbox'][name='check[]']");
                    if (checkbox) rowSelector = checkbox.name;

                    return {
                        row_index: rowIndex,
                        row_inline_actions: rowActions,
                        row_selector: rowSelector,
                        display_summary: displayValues.join(' | '),
                        raw_values: displayValues
                    };
                });

                    return {
                    table_name: tableName,
                    table_type: tableType,
                    columns: headers,
                    total_rows: dataRows.length,
                    rows: rows,
                    is_checkable: isCheckable
                };
            };

            // SQL页面跳过AJAX等待，直接扫描
            if (urlParams.has('sql')) {
                // SQL页面：执行一次扫描即可（无论sql是否为空）
                var sr = performScan();
                if (sr) {
                    tableFound = true;
                    lastScanResult = sr;
                }
            } else {
                // 非SQL页面：等待AJAX加载完成
                while (waitCount < maxRetries) {
                    var sr = performScan();
                    if (sr) {
                        tableFound = true;
                        lastScanResult = sr;
                        // 有数据行就停止
                        if (sr.rows.length > 0) break;
                        // 结构表/SQL结果无数据行也停止
                        if (sr.table_type !== 'data') break;
                        // data类型但无数据行，检查是否有checkable类（空表）
                        if (sr.is_checkable) break;
                    }
                    waitCount++;
                    if (waitCount >= maxRetries) break;
                    var sw = Date.now();
                    while (Date.now() - sw < retryDelay) { /* spin */ }
                }
            }
            

            // 如果还没找到数据表（且不是structure），尝试通过SQL查询获取
            if ((!tableFound || !lastScanResult || lastScanResult.rows.length === 0) && 
                (!lastScanResult || lastScanResult.table_type !== 'structure')) {
                var tableName = urlParams.get('table') || urlParams.get('select') || '';
                if (tableName) {
                    var sqlUrl = window.location.href.split('?')[0] + '?';
                    var params = [];
                    urlParams.forEach(function(val, key) { params.push(key + '=' + val); });
                    params.push('sql=SELECT%20*%20FROM%20' + encodeURIComponent(tableName) + '%20LIMIT%2010');
                    var sqlFullUrl = sqlUrl + params.join('&');
                    window.location.href = sqlFullUrl;
                    for (var srw = 0; srw < 6; srw++) {
                        var srr = performScan();
                        if (srr && srr.rows.length > 0) {
                            lastScanResult = srr;
                            tableFound = true;
                            break;
                        }
                        var sw2 = Date.now();
                        while (Date.now() - sw2 < retryDelay) { /* spin */ }
                    }
                }
            }

            // 如果找到的是structure table，自动导航到select=URL获取data table
            if (tableFound && lastScanResult && lastScanResult.table_type === 'structure') {
                var tableName = urlParams.get('table');
                if (tableName) {
                    // 构建select=URL
                    var currentUrl = window.location.href;
                    var base = currentUrl.split('?')[0];
                    var params = new URLSearchParams(currentUrl.split('?')[1] || '');
                    params.set('select', tableName);
                    params.delete('table');
                    var selectUrl = base + '?' + params.toString();
                    // 检查是否已经在select页面
                    if (!currentUrl.includes('select=' + tableName)) {
                        window.__AI_PENDING_NAV__ = selectUrl;
                        console.log('[AI] 设置pending_nav: ' + selectUrl);
                        // 不在这里做window.location.href，让MCP层处理
                    } else {
                        console.log('[AI] 已在select页面，不设置pending_nav');
                    }
                }
            }
            if (tableFound && lastScanResult) {
                var raw = lastScanResult;
                var userRows = raw.rows.map(function (r) {
                    return {
                        row_index: r.row_index,
                        user_description: describeTableRow(r, raw.columns),
                        row_inline_actions: r.row_inline_actions,
                        row_selector: r.row_selector,
                        display_summary: r.display_summary,
                        raw_values: r.raw_values
                    };
                });
                var userCols = raw.columns.map(function(c, i) {
                    return { index: i, name: c, user_description: '第' + (i+1) + '列: ' + c };
                });
                contextual_data_table = {
                    table_name: raw.table_name,
                    table_type: raw.table_type,
                    total_rows: raw.total_rows,
                    is_checkable: raw.is_checkable,
                    user_description: raw.table_type === 'structure'
                        ? '表「' + raw.table_name + '」的结构定义 — 显示列名、类型、长度等信息'
                        : '表「' + raw.table_name + '」的数据 — 共 ' + raw.total_rows + ' 行'
                            + (raw.is_checkable ? '，支持勾选批量操作' : '')
                            + '，可点击行内「编辑」/' + (raw.is_checkable ? '「删除」' : ''),
                    columns: userCols,
                    rows: userRows
                };
            }

            // ── 维度三：表单（用户视角） ──
            var form_params = Array.from(document.querySelectorAll("form")).map(function (form, fIdx) {
                var controls = Array.from(form.querySelectorAll("input, select, textarea"));
                var paramSpecs = controls.map(function (el) {
                    var name = el.name || '';
                    var tag = el.tagName.toLowerCase();
                    var type = el.type || '';
                    var paramType = "TEXT_INPUT";
                    var userDescription = '文本输入框';
                    var placeholder = el.placeholder || '';

                    if (name.indexOf("where[") === 0 || name.indexOf("columns[") === 0) {
                        if (name.indexOf("[col]") >= 0 || name.indexOf("[0][col]") >= 0) { 
                            paramType = "FILTER_COLUMN"; 
                            userDescription = '筛选列名 — 输入要筛选的列名（如 phone, email, name）'; 
                        }
                        else if (name.indexOf("[op]") >= 0 || name.indexOf("[0][op]") >= 0) { 
                            paramType = "FILTER_OPERATOR"; 
                            userDescription = '搜索运算符 — 可选值：=（精确匹配）、LIKE（包含匹配，值用%作通配符如%qq.com）、>、<、>=、<=、!=（不等于）'; 
                        }
                        else if (name.indexOf("[val]") >= 0 || name.indexOf("[0][val]") >= 0) { 
                            paramType = "FILTER_VALUE"; 
                            userDescription = '搜索值 — 输入要查找的内容。使用LIKE运算符时，%是通配符（%qq.com表示包含qq.com，%1表示尾号是1）'; 
                        }
                    } else if (name === 'limit') {
                        paramType = "PAGE_LIMIT";
                        userDescription = '每页行数 — 设置每页显示多少条记录';
                    } else if (name.indexOf("fields[") === 0) {
                        var fieldName = name.replace('fields[', '').replace(']', '');
                        paramType = "FIELD_VALUE";
                        userDescription = '字段「' + fieldName + '」的值 — 修改或填入数据';
                    } else if (name === 'token') {
                        paramType = "CSRF_TOKEN";
                        userDescription = '安全验证令牌 — 必须原样保留，不可修改';
                    } else if (type === 'submit') {
                        paramType = "SUBMIT_TRIGGER";
                        userDescription = '提交按钮 — 点击执行操作';
                    } else if (name === 'lang') {
                        paramType = "LANGUAGE";
                        userDescription = '界面语言 — 选择显示语言（中文/英文等）';
                    } else if (name.indexOf("auth[") === 0) {
                        paramType = "AUTH_PARAM";
                        var authField = name.replace('auth[', '').replace(']', '');
                        var authDescs = { server: '服务器地址', username: '登录用户名', password: '登录密码', db: '目标数据库', driver: '数据库驱动类型', permanent: '记住登录状态' };
                        userDescription = (authDescs[authField] || authField) + ' — 登录认证信息';
                    } else if (name === 'query') {
                        paramType = "SQL_QUERY";
                        userDescription = 'SQL 查询语句 — 输入要执行的 SQL';
                    } else if (tag === 'select') {
                        paramType = "SELECT_DROPDOWN";
                        userDescription = '下拉选择框';
                    }

                    var options = [];
                    if (tag === 'select') {
                        options = Array.from(el.options).map(function (o) {
                            return { text: o.text, value: o.value };
                        });
                    }

                    return {
                        name: name,
                        param_type: paramType,
                        user_description: userDescription + (placeholder ? '（占位提示: ' + placeholder + '）' : ''),
                        current_value: el.value || '',
                        placeholder: placeholder,
                        options: options,
                        required: el.required
                    };
                }).filter(function (p) { return p.name || p.param_type === 'SUBMIT_TRIGGER'; });

                return {
                    form_index: fIdx,
                    user_purpose: describeForm({ param_specs: paramSpecs }, fIdx),
                    action: form.getAttribute('action') || '',
                    method: form.method || 'get',
                    param_specs: paramSpecs
                };
            });

            // ── 维度四：当前URL参数快照 ──
            var current_params = {};
            urlParams.forEach(function (v, k) { current_params[k] = v; });

            return {
                status: "success",
                data: {
                    page_title: document.title || 'Adminer',
                    context_url: window.location.href,
                    // 用户视角页面描述
                    page_description: getPageDescription({
                        page_title: document.title,
                        db: urlParams.get('db') || '',
                        table: urlParams.get('table') || urlParams.get('select') || '',
                        edit_table: urlParams.get('edit') || '',
                        is_sql_page: urlParams.has('sql'),
                        is_edit_page: urlParams.has('edit'),
                        is_import_page: urlParams.has('import'),
                        is_dump_page: urlParams.has('dump'),
                        is_create_page: urlParams.has('create'),
                        is_login_page: !urlParams.has('server')
                    }),
                    // 原始技术参数（供AI拼URL使用）
                    current_url_params: current_params,
                    // 导航能力（带用户描述）
                    navigation_actions: navigation_actions,
                    // 数据表（带用户描述）
                    contextual_data_table: contextual_data_table,
                    pending_nav: window.__AI_PENDING_NAV__ || null,

                    // 表单（带用户描述）
                    interactive_forms: form_params
                }
            };

        } catch (e) {
            return { status: "error", message: "扫描崩溃: " + e.message };
        }
    };

    // ─────────────────────────────────────────────
    // 3. 执行驱动引擎 — URL导航
    // ─────────────────────────────────────────────
    window.__AI_DRIVER__ = function (paramsStr) {
        try {
            var params = typeof paramsStr === 'string' ? JSON.parse(paramsStr) : paramsStr;

            if (params.mode === 'NAVIGATE') {
                if (!params.target_url) {
                    return { status: "error", message: "缺少跳转目标" };
                }
                // 将table=URL自动转换为select=URL（查看数据而不是结构）
                var navUrl = params.target_url;
                if (navUrl.includes('table=') && !navUrl.includes('select=') && !navUrl.includes('sql=')) {
                    try {
                        var urlObj = new URL(navUrl, window.location.origin);
                        var tableVal = urlObj.searchParams.get('table');
                        if (tableVal) {
                            urlObj.searchParams.delete('table');
                            urlObj.searchParams.set('select', tableVal);
                            navUrl = urlObj.pathname + urlObj.search;
                            console.log('[AI] 转换table=URL为select=URL: ' + params.target_url + ' -> ' + navUrl);
                        }
                    } catch(e) {}
                }
                window.location.href = navUrl;
                return { status: "success", message: "页面跳转已触发" };
            }

            if (params.mode === 'SUBMIT_FORM') {
                var formIndex = params.form_action ? params.form_action.form_index : -1;
                var fields = params.form_action ? (params.form_action.fields || {}) : {};
                var clickSubmitName = params.form_action ? params.form_action.click_submit_name : '';

                var forms = document.querySelectorAll("form");
                var form = formIndex >= 0 && formIndex < forms.length ? forms[formIndex] : null;

                if (!form) {
                    return { status: "error", message: "未找到索引为 " + formIndex + " 的表单" };
                }

                var allControls = Array.from(form.querySelectorAll("input, select, textarea"));
                allControls.forEach(function (el) {
                    if (fields.hasOwnProperty(el.name)) {
                        el.value = fields[el.name];
                        el.dispatchEvent(new Event('change', { bubbles: true }));
                        el.dispatchEvent(new Event('input', { bubbles: true }));
                    }
                });

                if (clickSubmitName) {
                    var btn = form.querySelector("input[type='submit'][name='" + clickSubmitName + "'], button[name='" + clickSubmitName + "']");
                    if (btn) { btn.click(); return { status: "success", message: "已通过指定按钮提交" }; }
                }

                var submitBtn = form.querySelector("input[type='submit'], button[type='submit']");
                if (submitBtn) { submitBtn.click(); return { status: "success", message: "已提交表单" }; }

                form.submit();
                return { status: "success", message: "表单已提交" };
            }

            return { status: "error", message: "未知模式: " + (params.mode || 'undefined') };
        } catch (e) {
            return { status: "error", message: e.message };
        }
    };

    // 页面加载后自动尝试登录
    __AI_AUTO_LOGIN__();
    window.__AI_PROXY_INITIALIZED__ = true;
    console.log("[Adminer AI Cockpit] v4 驱动注入成功（用户视角模式）。")
    }

