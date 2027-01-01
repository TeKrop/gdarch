// Shows the open issues with the `roadmap` label as cards on the roadmap page, grouped by
// their `area:` label. The link to them alone stays when GitHub's API doesn't answer, for
// example past its limit of 60 requests an hour per IP address.
// shortcut: shows at most 100 issues, the API's page size; follow its pages past that.
const OTHER = 'Other';
const roadmapLink = document.querySelector('.md-content a[href$="label%3Aroadmap"]');
if (roadmapLink) {
    fetch('https://api.github.com/repos/TeKrop/gdarch/issues?labels=roadmap&state=open&per_page=100')
        .then((response) => (response.ok ? response.json() : []))
        .then((issues) => roadmapLink.closest('p').after(...areas(issues)))
        .catch(() => {});
}

// A heading and a grid of cards for each area, by name, with the issues without one last.
// The API returns pull requests as issues too, so they are left out.
function areas(issues) {
    const groups = Object.groupBy(issues.filter((issue) => !issue.pull_request), areaName);
    return Object.keys(groups)
        .sort((a, b) => (a === OTHER) - (b === OTHER) || a.localeCompare(b))
        .flatMap((name) => {
            const heading = document.createElement('h2');
            heading.textContent = name;
            return [heading, cards(groups[name])];
        });
}

// The description of the issue's `area:` label, such as "Command line" for `area:cli`.
function areaName(issue) {
    return issue.labels.find((label) => label.name.startsWith('area:'))?.description || OTHER;
}

// The theme styles a list in `.grid.cards` as cards.
function cards(issues) {
    const grid = document.createElement('div');
    grid.className = 'grid cards';
    const list = document.createElement('ul');
    for (const issue of issues) {
        const link = document.createElement('a');
        link.href = issue.html_url;
        link.textContent = issue.title;
        const title = document.createElement('strong');
        title.append(link);
        const item = document.createElement('li');
        item.append(title, ` #${issue.number}`);
        list.append(item);
    }
    grid.append(list);
    return grid;
}
